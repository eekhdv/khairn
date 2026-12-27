import type { ReactNode } from "react";

export type NavSection = "live" | "history" | "knowledge" | "settings";

interface WorkspaceLayoutProps {
  activeSection: NavSection;
  sidebarOpen: boolean;
  rightRailContent: ReactNode | null;
  topBar: ReactNode;
  bottomBar?: ReactNode | null;
  children: ReactNode;
  onSelectSection: (section: NavSection) => void;
}

const NAV_ITEMS: Array<{ id: NavSection; label: string }> = [
  { id: "live", label: "Meeting" },
  { id: "history", label: "History" },
  { id: "knowledge", label: "Knowledge" },
  { id: "settings", label: "Settings" },
];

export function WorkspaceLayout({
  activeSection,
  sidebarOpen,
  rightRailContent,
  topBar,
  bottomBar = null,
  children,
  onSelectSection,
}: WorkspaceLayoutProps) {
  return (
    <div className="khairn-shell">
      {topBar}

      <div className="khairn-body">
        {sidebarOpen && (
          <aside className="khairn-left-rail" aria-label="Workspace navigation">
            <nav style={{ display: "grid", gap: "var(--space-1)" }}>
              {NAV_ITEMS.map((item) => (
                <button
                  key={item.id}
                  type="button"
                  className="khairn-nav-btn"
                  aria-current={activeSection === item.id ? "page" : undefined}
                  onClick={() => onSelectSection(item.id)}
                >
                  {item.label}
                </button>
              ))}
            </nav>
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
