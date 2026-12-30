import { useEffect, useState } from "react";
import {
  acceptAutoRecordPrompt,
  discardMeeting,
  focusMainWindow,
  getActiveMeeting,
  getAutoRecordStatus,
  getSettings,
  ignoreAutoRecordPrompt,
  onAutoRecordPrompt,
} from "@/shared/api";
import type { AutoRecordPromptPayload } from "@/shared/api/types";

export function CallToastWindow() {
  const [prompt, setPrompt] = useState<AutoRecordPromptPayload | null>(null);

  useEffect(() => {
    let active = true;
    let hideTimer: number | null = null;

    void getSettings().then((s) => {
      if (active) document.documentElement.dataset.theme = s.theme;
    });

    // Hydrate from live backend state in case the initial event raced WebView mount.
    void Promise.all([getAutoRecordStatus(), getActiveMeeting()]).then(([status, detail]) => {
      if (!active) return;
      setPrompt((prev) => {
        if (prev) return prev;
        if (status.phase === "prompting" && status.activeCall) {
          return {
            kind: "ask",
            appLabel: status.activeCall.appLabel,
            meetingId: null,
            message: "Start recording this call?",
            autoHideMs: 0,
          };
        }
        if (
          status.phase === "recording" &&
          status.triggerSource === "auto" &&
          detail
        ) {
          return {
            kind: "autoStarted",
            appLabel: status.activeCall?.appLabel ?? detail.meeting.detectedApp ?? "Call",
            meetingId: detail.meeting.id,
            message: "Auto-started via OS audio stream",
            autoHideMs: 6000,
          };
        }
        return null;
      });
    });

    let unlisten: (() => void) | null = null;
    void onAutoRecordPrompt((payload) => {
      if (!active) return;
      if (hideTimer !== null) {
        window.clearTimeout(hideTimer);
        hideTimer = null;
      }
      if (payload.kind === "hidden") {
        setPrompt(null);
        return;
      }
      setPrompt(payload);
      if (payload.autoHideMs > 0) {
        hideTimer = window.setTimeout(() => {
          setPrompt(null);
        }, payload.autoHideMs);
      }
    }).then((fn) => {
      if (active) unlisten = fn;
      else fn();
    });

    return () => {
      active = false;
      if (hideTimer !== null) window.clearTimeout(hideTimer);
      if (unlisten) unlisten();
    };
  }, []);

  if (!prompt) {
    return null;
  }

  return (
    <div className="khairn-call-toast-window">
      <div className="khairn-os-toast" role="alert">
        <div className="khairn-toast-top">
          <div className="khairn-toast-title">
            <span
              className={`khairn-led-dot${prompt.kind === "autoStarted" ? " coral" : ""}`}
              aria-hidden="true"
            />
            <span>
              {prompt.kind === "autoStarted"
                ? `Recording · ${prompt.appLabel}`
                : `${prompt.appLabel} detected`}
            </span>
          </div>
          <button
            type="button"
            className="khairn-icon-btn"
            aria-label="Dismiss call prompt"
            onClick={() => void ignoreAutoRecordPrompt().then(() => setPrompt(null))}
          >
            ×
          </button>
        </div>

        <div className="khairn-toast-sub">{prompt.message}</div>

        <div className="khairn-toast-actions">
          {prompt.kind === "ask" ? (
            <>
              <button
                type="button"
                className="khairn-toast-btn primary"
                onClick={() => void acceptAutoRecordPrompt().then(() => setPrompt(null))}
              >
                Record
              </button>
              <button
                type="button"
                className="khairn-toast-btn"
                onClick={() => void ignoreAutoRecordPrompt().then(() => setPrompt(null))}
              >
                Ignore
              </button>
            </>
          ) : (
            <>
              <button
                type="button"
                className="khairn-toast-btn"
                onClick={() => void focusMainWindow()}
              >
                Open notes
              </button>
              {prompt.meetingId && (
                <button
                  type="button"
                  className="khairn-toast-btn danger"
                  onClick={() => {
                    const id = prompt.meetingId;
                    if (id) {
                      void discardMeeting(id).then(() => setPrompt(null));
                    }
                  }}
                >
                  Discard
                </button>
              )}
            </>
          )}
        </div>
      </div>
    </div>
  );
}
