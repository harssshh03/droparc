package bridge

import (
	"bufio"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"sync"
	"sync/atomic"
	"time"
)

// Request is sent as a single JSON line on stdin to droparc-engine.
type Request struct {
	ID     string `json:"id"`
	Op     string `json:"op"`
	Input  string `json:"input,omitempty"`
	Target string `json:"target,omitempty"`
	Mode   string `json:"mode,omitempty"`
	Page   *int   `json:"page,omitempty"`
	X      *int   `json:"x,omitempty"`
	Y      *int   `json:"y,omitempty"`
	W      *int   `json:"w,omitempty"`
	H      *int   `json:"h,omitempty"`
}

// Response is read as JSON lines from droparc-engine stdout.
type Response struct {
	Type   string          `json:"type"` // "progress" | "ok" | "err"
	ID     string          `json:"id"`
	Pct    int             `json:"pct,omitempty"`
	Result json.RawMessage `json:"result,omitempty"`
	Error  string          `json:"error,omitempty"`
}

// Client manages the lifecycle of the bundled droparc-engine helper subprocess.
// It supports cancellation, per-request timeouts, progress callbacks, and clean shutdown.
type Client struct {
	mu      sync.Mutex
	cmd     *exec.Cmd
	stdin   io.WriteCloser
	stdout  *bufio.Scanner
	binPath string
	seq     atomic.Uint64
}

// LocateBinary finds the bundled droparc-engine beside the app executable.
func LocateBinary() (string, error) {
	exe, err := os.Executable()
	if err != nil {
		return "", fmt.Errorf("resolve executable: %w", err)
	}
	dir := filepath.Dir(exe)
	name := "droparc-engine"
	if runtime.GOOS == "windows" {
		name = "droparc-engine.exe"
	}
	candidates := []string{
		filepath.Join(dir, name),
		filepath.Join(dir, "bin", name),
		filepath.Join(dir, "..", "Resources", name), // macOS .app bundle
		filepath.Join("bin", name),                  // local dev via fetch-engine
	}
	for _, c := range candidates {
		if info, err := os.Stat(c); err == nil && !info.IsDir() {
			return c, nil
		}
	}
	return "", fmt.Errorf("bundled helper %s not found; run desktop-go/scripts/fetch-engine first", name)
}

func New(binPath string) *Client {
	return &Client{binPath: binPath}
}

func (c *Client) ensureStarted(ctx context.Context) error {
	if c.cmd != nil && c.cmd.Process != nil {
		return nil
	}
	cmd := exec.CommandContext(ctx, c.binPath)
	stdin, err := cmd.StdinPipe()
	if err != nil {
		return fmt.Errorf("engine stdin pipe: %w", err)
	}
	stdout, err := cmd.StdoutPipe()
	if err != nil {
		return fmt.Errorf("engine stdout pipe: %w", err)
	}
	if err := cmd.Start(); err != nil {
		return fmt.Errorf("start droparc-engine: %w", err)
	}
	sc := bufio.NewScanner(stdout)
	sc.Buffer(make([]byte, 64*1024), 16*1024*1024)
	c.cmd, c.stdin, c.stdout = cmd, stdin, sc
	return nil
}

// Call executes one request with timeout and progress callback.
// Cancelling ctx terminates the helper subprocess immediately so stuck jobs never hang.
func (c *Client) Call(ctx context.Context, req Request, timeout time.Duration, onProgress func(pct int)) (json.RawMessage, error) {
	if timeout <= 0 {
		timeout = 2 * time.Minute
	}
	ctx, cancel := context.WithTimeout(ctx, timeout)
	defer cancel()

	c.mu.Lock()
	defer c.mu.Unlock()

	if err := c.ensureStarted(ctx); err != nil {
		return nil, err
	}
	if req.ID == "" {
		req.ID = fmt.Sprintf("%d", c.seq.Add(1))
	}
	line, err := json.Marshal(req)
	if err != nil {
		return nil, fmt.Errorf("marshal request: %w", err)
	}
	if _, err := c.stdin.Write(append(line, '\n')); err != nil {
		_ = c.killLocked()
		return nil, fmt.Errorf("write request: %w", err)
	}

	type readRes struct {
		resp Response
		err  error
	}
	ch := make(chan readRes, 1)
	go func() {
		defer func() {
			if r := recover(); r != nil {
				ch <- readRes{err: fmt.Errorf("engine reader panic: %v", r)}
			}
		}()
		for c.stdout.Scan() {
			var r Response
			if err := json.Unmarshal(c.stdout.Bytes(), &r); err != nil {
				ch <- readRes{err: fmt.Errorf("invalid engine response: %w", err)}
				return
			}
			if r.Type == "progress" {
				if onProgress != nil {
					onProgress(r.Pct)
				}
				continue
			}
			ch <- readRes{resp: r}
			return
		}
		if err := c.stdout.Err(); err != nil {
			ch <- readRes{err: fmt.Errorf("engine stream error: %w", err)}
			return
		}
		ch <- readRes{err: errors.New("droparc-engine exited unexpectedly")}
	}()

	select {
	case <-ctx.Done():
		_ = c.killLocked()
		return nil, fmt.Errorf("engine request %s aborted: %w", req.Op, ctx.Err())
	case res := <-ch:
		if res.err != nil {
			_ = c.killLocked()
			return nil, res.err
		}
		if res.resp.Type == "err" {
			return nil, fmt.Errorf("engine error (%s): %s", req.Op, res.resp.Error)
		}
		return res.resp.Result, nil
	}
}

// Close kills the helper subprocess cleanly during app shutdown.
func (c *Client) Close() error {
	c.mu.Lock()
	defer c.mu.Unlock()
	return c.killLocked()
}

func (c *Client) killLocked() error {
	if c.stdin != nil {
		_ = c.stdin.Close()
		c.stdin = nil
	}
	var err error
	if c.cmd != nil && c.cmd.Process != nil {
		err = c.cmd.Process.Kill()
		_, _ = c.cmd.Process.Wait()
	}
	c.cmd, c.stdout = nil, nil
	return err
}
