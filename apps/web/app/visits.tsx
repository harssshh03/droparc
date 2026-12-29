"use client";
import { Analytics } from "@vercel/analytics/next";

/** Vercel's visit counter. Unlike Databuddy it doesn't look at Global Privacy Control itself, and /privacy promises that both do. */
export const Visits = () => <Analytics beforeSend={(e) => ((navigator as { globalPrivacyControl?: boolean }).globalPrivacyControl ? null : e)} />;
