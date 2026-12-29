interface SwitchProps {
  id?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
  "aria-labelledby"?: string;
  "aria-label"?: string;
  "aria-describedby"?: string;
}

export function Switch({
  id,
  checked,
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
      className="khairn-switch"
      onClick={() => onChange(!checked)}
      {...ariaProps}
    >
      <span className="khairn-switch-thumb" aria-hidden="true" />
    </button>
  );
}
