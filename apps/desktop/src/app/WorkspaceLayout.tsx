import type { ReactNode } from "react";

export type NavSection = "live" | "history" | "knowledge";

interface WorkspaceLayoutProps {
  activeSection: NavSection;
  sidebarOpen: boolean;
  settingsOpen?: boolean;
  isRecording?: boolean;
  settingsShortcutLabel?: string;
  rightRailContent: ReactNode | null;
  topBar: ReactNode;
  bottomBar?: ReactNode | null;
  children: ReactNode;
  onSelectSection: (section: NavSection) => void;
  onOpenSettings?: () => void;
}

function MeetingIcon() {
  return (
    <svg width="16" height="16" viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <circle cx="8" cy="8" r="5.5" stroke="currentColor" strokeWidth="1.35" />
      <circle cx="8" cy="8" r="2" fill="currentColor" />
    </svg>
  );
}

function HistoryIcon() {
  return (
    <svg width="16" height="16" viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <circle cx="8" cy="8" r="5.5" stroke="currentColor" strokeWidth="1.35" />
      <path
        d="M8 5V8.2L10.3 9.6"
        stroke="currentColor"
        strokeWidth="1.35"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

function KnowledgeIcon() {
  return (
    <svg width="16" height="16" viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <path
        d="M8 3.6C6.7 2.8 4.9 2.7 2.8 3.2V12.2C4.9 11.7 6.7 11.8 8 12.6C9.3 11.8 11.1 11.7 13.2 12.2V3.2C11.1 2.7 9.3 2.8 8 3.6Z"
        stroke="currentColor"
        strokeWidth="1.35"
        strokeLinejoin="round"
      />
      <line x1="8" y1="3.6" x2="8" y2="12.6" stroke="currentColor" strokeWidth="1.25" />
    </svg>
  );
}

function SettingsIcon() {
  return (
    <svg width="16" height="16" viewBox="0 0 16 16" fill="none" aria-hidden="true">
      <circle cx="8" cy="8" r="2.2" stroke="currentColor" strokeWidth="1.35" />
      <path
        d="M8 2.1V3.5M8 12.5V13.9M2.1 8H3.5M12.5 8H13.9M3.8 3.8L4.8 4.8M11.2 11.2L12.2 12.2M12.2 3.8L11.2 4.8M4.8 11.2L3.8 12.2"
        stroke="currentColor"
        strokeWidth="1.35"
        strokeLinecap="round"
      />
    </svg>
  );
}

const NAV_ITEMS: Array<{ id: NavSection; label: string; icon: () => ReactNode }> = [
  { id: "live", label: "Meeting", icon: MeetingIcon },
  { id: "history", label: "History", icon: HistoryIcon },
  { id: "knowledge", label: "Knowledge", icon: KnowledgeIcon },
];

export function WorkspaceLayout({
  activeSection,
  sidebarOpen,
  settingsOpen = false,
  isRecording = false,
  settingsShortcutLabel = "⌘,",
  rightRailContent,
  topBar,
  bottomBar = null,
  children,
  onSelectSection,
  onOpenSettings,
}: WorkspaceLayoutProps) {
  return (
    <div className="khairn-shell">
      {topBar}

      <div className="khairn-body">
        {sidebarOpen && (
          <aside className="khairn-left-rail" aria-label="Workspace navigation">
            <nav style={{ display: "grid", gap: "var(--space-1)" }}>
              {NAV_ITEMS.map((item) => {
                const Icon = item.icon;
                const showRecDot = item.id === "live" && isRecording;
                return (
                  <button
                    key={item.id}
                    type="button"
                    className="khairn-nav-btn"
                    aria-current={activeSection === item.id && !settingsOpen ? "page" : undefined}
                    onClick={() => onSelectSection(item.id)}
                  >
                    <Icon />
                    <span>{item.label}</span>
                    {showRecDot && (
                      <>
                        <span
                          className="khairn-nav-rec-dot"
                          data-testid="sidebar-recording-dot"
                          aria-hidden="true"
                        />
                        <span className="sr-only"> (recording)</span>
                      </>
                    )}
                  </button>
                );
              })}
            </nav>

            {onOpenSettings && (
              <div className="khairn-sidebar-footer">
                <button
                  type="button"
                  className="khairn-nav-btn"
                  aria-current={settingsOpen ? "page" : undefined}
                  title={`Settings (${settingsShortcutLabel})`}
                  onClick={onOpenSettings}
                >
                  <SettingsIcon />
                  <span>Settings</span>
                </button>
              </div>
            )}
          </aside>
        )}

        <div className="khairn-center">
          <main className="khairn-sanctuary">{children}</main>
          {bottomBar}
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
