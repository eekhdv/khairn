export type SwitchTone = "periwinkle" | "sage";

interface SwitchProps {
  id?: string;
  checked: boolean;
  tone?: SwitchTone;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  "aria-labelledby"?: string;
  "aria-label"?: string;
  "aria-describedby"?: string;
}

export function Switch({
  id,
  checked,
  tone = "periwinkle",
  onChange,
  disabled = false,
  ...ariaProps
}: SwitchProps) {
  return (
    <button
      id={id}
      type="button"
      role="switch"
      aria-checked={checked}
      disabled={disabled}
      className={`khairn-pebble-switch tone-${tone}`}
      onClick={() => onChange(!checked)}
      {...ariaProps}
    />
  );
}
