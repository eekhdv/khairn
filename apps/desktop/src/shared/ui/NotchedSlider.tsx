export interface NotchedOption {
  value: number;
  label: string;
}

interface NotchedSliderProps {
  value: number;
  options: NotchedOption[];
  ariaLabel: string;
  onChange: (value: number) => void;
}

const THUMB_POSITIONS = ["6%", "36%", "66%", "94%"];

export function NotchedSlider({
  value,
  options,
  ariaLabel,
  onChange,
}: NotchedSliderProps) {
  const activeIdx = Math.max(
    0,
    options.findIndex((opt) => opt.value === value),
  );
  const thumbLeft =
    THUMB_POSITIONS[activeIdx] ??
    `${Math.round((activeIdx / Math.max(1, options.length - 1)) * 88 + 6)}%`;

  const handleKeyDown = (event: React.KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "ArrowRight" || event.key === "ArrowUp") {
      event.preventDefault();
      const next = options[Math.min(options.length - 1, activeIdx + 1)];
      if (next) onChange(next.value);
    } else if (event.key === "ArrowLeft" || event.key === "ArrowDown") {
      event.preventDefault();
      const prev = options[Math.max(0, activeIdx - 1)];
      if (prev) onChange(prev.value);
    }
  };

  return (
    <div
      className="khairn-notched-slider"
      role="radiogroup"
      aria-label={ariaLabel}
      onKeyDown={handleKeyDown}
    >
      <div className="khairn-notched-track" aria-hidden="true">
        {options.map((opt) => (
          <span key={opt.value} className="khairn-notched-tick" />
        ))}
        <span className="khairn-notched-thumb" style={{ left: thumbLeft }} />
      </div>
      <div className="khairn-notched-labels mono">
        {options.map((opt) => {
          const isSelected = opt.value === value;
          return (
            <button
              key={opt.value}
              type="button"
              role="radio"
              aria-checked={isSelected}
              className={`khairn-notched-label-btn${isSelected ? " active" : ""}`}
              onClick={() => onChange(opt.value)}
            >
              {opt.label}
            </button>
          );
        })}
      </div>
    </div>
  );
}
