//! The Windows share window (Nearby Sharing, mail, chat apps).
use windows::core::{factory, Interface, Result, HSTRING};
use windows::ApplicationModel::DataTransfer::{DataRequestedEventArgs, DataTransferManager};
use windows::Foundation::TypedEventHandler;
use windows::Storage::{IStorageItem, StorageFile};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::IDataTransferManagerInterop;

/// Must run on the thread that owns `hwnd`.
pub fn show(hwnd: *mut std::ffi::c_void, paths: Vec<String>) -> Result<()> {
    let hwnd = HWND(hwnd);
    let interop: IDataTransferManagerInterop = factory::<DataTransferManager, IDataTransferManagerInterop>()?;
    let mgr: DataTransferManager = unsafe { interop.GetForWindow(hwnd)? };
    let token = std::sync::Arc::new(std::sync::Mutex::new(None));
    let t2 = token.clone();
    let handler = TypedEventHandler::<DataTransferManager, DataRequestedEventArgs>::new(move |sender, args| {
        let Some(args) = args.as_ref() else { return Ok(()) };
        let req = args.Request()?;
        let wait = req.GetDeferral()?;
        let data = req.Data()?;
        let title = paths[0].rsplit(['\\', '/']).next().unwrap_or("File").to_string();
        data.Properties()?.SetTitle(&HSTRING::from(if paths.len() > 1 { format!("{} files", paths.len()) } else { title }))?;
        let paths = paths.clone();
        std::thread::spawn(move || {
            let run = || -> Result<()> {
                let mut items: Vec<Option<IStorageItem>> = Vec::new();
                for p in &paths {
                    items.push(Some(StorageFile::GetFileFromPathAsync(&HSTRING::from(p.as_str()))?.join()?.cast()?));
                }
                let list = windows::Foundation::Collections::IIterable::<IStorageItem>::from_marshaled(items)?;
                data.SetStorageItemsReadOnly(&list)
            };
            if let Err(e) = run() {
                crate::logfile::log(format!("share failed: {e}"));
            }
            let _ = wait.Complete();
        });
        // One share, one handler.
        if let Some(t) = t2.lock().ok().and_then(|mut g| g.take()) {
            if let Some(m) = sender.as_ref() {
                let _ = m.RemoveDataRequested(t);
            }
        }
        Ok(())
    });
    let t = mgr.DataRequested(&handler)?;
    if let Ok(mut g) = token.lock() {
        *g = Some(t);
    }
    unsafe { interop.ShowShareUIForWindow(hwnd) }
}
