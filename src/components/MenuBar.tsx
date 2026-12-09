import { useEffect, useRef, useState } from "react";

export interface MenuAction {
  label: string;
  shortcut?: string;
  disabled?: boolean;
  onSelect: () => void;
}

export type MenuEntry = MenuAction | "separator";

export interface MenuDefinition {
  label: string;
  items: MenuEntry[];
}

interface MenuBarProps {
  menus: MenuDefinition[];
}

export function MenuBar({ menus }: MenuBarProps) {
  const [openMenu, setOpenMenu] = useState<string | null>(null);
  const rootRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!openMenu) return;

    function handlePointerDown(event: MouseEvent) {
      if (!rootRef.current?.contains(event.target as Node)) {
        setOpenMenu(null);
      }
    }

    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        setOpenMenu(null);
      }
    }

    document.addEventListener("mousedown", handlePointerDown);
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("mousedown", handlePointerDown);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [openMenu]);

  return (
    <header className="menubar" ref={rootRef}>
      <nav className="menubar-menus" role="menubar" aria-label="主菜单">
        {menus.map((menu) => (
          <div className="menu-root" key={menu.label}>
            <button
              type="button"
              className={`menu-trigger ${openMenu === menu.label ? "is-open" : ""}`}
              aria-haspopup="menu"
              aria-expanded={openMenu === menu.label}
              onClick={() =>
                setOpenMenu((current) =>
                  current === menu.label ? null : menu.label,
                )
              }
              onMouseEnter={() => {
                if (openMenu) setOpenMenu(menu.label);
              }}
            >
              {menu.label}
            </button>

            {openMenu === menu.label && (
              <div className="menu-dropdown" role="menu">
                {menu.items.map((item, index) =>
                  item === "separator" ? (
                    <div
                      className="menu-separator"
                      key={`separator-${index}`}
                      role="separator"
                    />
                  ) : (
                    <button
                      type="button"
                      className="menu-item"
                      disabled={item.disabled}
                      key={item.label}
                      role="menuitem"
                      onClick={() => {
                        setOpenMenu(null);
                        item.onSelect();
                      }}
                    >
                      <span>{item.label}</span>
                      {item.shortcut && (
                        <span className="menu-shortcut">{item.shortcut}</span>
                      )}
                    </button>
                  ),
                )}
              </div>
            )}
          </div>
        ))}
      </nav>
    </header>
  );
}
