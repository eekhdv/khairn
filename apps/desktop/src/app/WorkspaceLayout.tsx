import type { ReactNode } from "react";

export type NavSection = "live" | "history" | "knowledge" | "settings";

interface WorkspaceLayoutProps {
  activeSection: NavSection;
  sidebarExpanded: boolean;
  isRecording?: boolean;
  isPaused?: boolean;
  isArmed?: boolean;
  settingsShortcutLabel?: string;
  rightRailContent: ReactNode | null;
  topBar: ReactNode;
  floatingOverlay?: ReactNode | null;
  children: ReactNode;
  onSelectSection: (section: NavSection) => void;
}

function MeetingIcon() {
  return (
    <svg width="17" height="17" viewBox="0 0 18 18" fill="none" stroke="currentColor" strokeWidth="1.5" aria-hidden="true">
      <circle cx="9" cy="9" r="6.5" />
      <circle cx="9" cy="9" r="2.2" fill="currentColor" stroke="none" />
    </svg>
  );
}

function HistoryIcon() {
  return (
    <svg width="17" height="17" viewBox="0 0 18 18" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" aria-hidden="true">
      <circle cx="9" cy="9" r="6.5" />
      <path d="M9 5.5V9L11.5 10.5" />
    </svg>
  );
}

function KnowledgeIcon() {
  return (
    <svg width="17" height="17" viewBox="0 0 18 18" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinejoin="round" aria-hidden="true">
      <path d="M3 4.5C3 3.7 3.7 3 4.5 3H9V15H4.5C3.7 15 3 14.3 3 13.5V4.5Z" />
      <path d="M15 4.5C15 3.7 14.3 3 13.5 3H9V15H13.5C14.3 15 15 14.3 15 13.5V4.5Z" />
    </svg>
  );
}

function SettingsIcon() {
  return (
    <svg width="17" height="17" viewBox="0 0 18 18" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" aria-hidden="true">
      <circle cx="9" cy="9" r="2.5" />
      <path d="M9 2.5V4M9 14V15.5M2.5 9H4M14 9H15.5M4.4 4.4L5.5 5.5M12.5 12.5L13.6 13.6M13.6 4.4L12.5 5.5M5.5 12.5L4.4 13.6" />
    </svg>
  );
}

const NAV_ITEMS: Array<{ id: Exclude<NavSection, "settings">; label: string; icon: () => ReactNode }> = [
  { id: "live", label: "Meeting", icon: MeetingIcon },
  { id: "history", label: "History", icon: HistoryIcon },
  { id: "knowledge", label: "Knowledge", icon: KnowledgeIcon },
];

export function WorkspaceLayout({
  activeSection,
  sidebarExpanded,
  isRecording = false,
  isPaused = false,
  isArmed = false,
  settingsShortcutLabel = "⌘,",
  rightRailContent,
  topBar,
  floatingOverlay = null,
  children,
  onSelectSection,
}: WorkspaceLayoutProps) {
  const ledState = isPaused ? "paused" : isRecording ? "recording" : isArmed ? "armed" : null;

  return (
    <div className="khairn-shell">
      {topBar}

      <div className="khairn-body">
        <nav
          className={`khairn-left-rail${sidebarExpanded ? " expanded" : ""}`}
          aria-label="Primary navigation"
        >
          <div className="khairn-rail-group">
            {NAV_ITEMS.map((item) => {
              const Icon = item.icon;
              const showLed = item.id === "live" && ledState !== null;
              return (
                <button
                  key={item.id}
                  type="button"
                  className="khairn-nav-btn"
                  title={item.label}
                  aria-label={
                    showLed && ledState === "paused"
                      ? `${item.label} (paused)`
                      : showLed && ledState === "recording"
                        ? `${item.label} (recording)`
                        : showLed && ledState === "armed"
                          ? `${item.label} (watching)`
                          : item.label
                  }
                  aria-current={activeSection === item.id ? "page" : undefined}
                  onClick={() => onSelectSection(item.id)}
                >
                  <span className="khairn-rail-icon-wrap">
                    <Icon />
                    {showLed && (
                      <span
                        className={`khairn-rail-led ${ledState}`}
                        data-testid={
                          ledState === "paused"
                            ? "sidebar-paused-dot"
                            : ledState === "recording"
                              ? "sidebar-recording-dot"
                              : "sidebar-armed-dot"
                        }
                        aria-hidden="true"
                      />
                    )}
                  </span>
                  <span className="khairn-rail-label">{item.label}</span>
                </button>
              );
            })}
          </div>

          <div className="khairn-rail-group">
            <button
              type="button"
              className="khairn-nav-btn"
              title={`Settings (${settingsShortcutLabel})`}
              aria-label="Settings"
              aria-current={activeSection === "settings" ? "page" : undefined}
              onClick={() => onSelectSection("settings")}
            >
              <span className="khairn-rail-icon-wrap">
                <SettingsIcon />
              </span>
              <span className="khairn-rail-label">Settings</span>
            </button>
          </div>
        </nav>

        <div className="khairn-center">
          <main className="khairn-sanctuary">{children}</main>
          {floatingOverlay}
        </div>

        {rightRailContent !== null && (
          <aside className="khairn-right-rail" aria-label="Context rail">
            {rightRailContent}
          </aside>
        )}
      </div>
    </div>
  );
}
