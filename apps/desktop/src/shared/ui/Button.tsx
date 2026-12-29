import type { ButtonHTMLAttributes, ReactNode } from "react";

export type ButtonVariant =
  | "default"
  | "primary"
  | "quiet"
  | "recording"
  | "danger"
  | "danger-quiet";

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant;
  children: ReactNode;
}

const VARIANT_CLASSES: Record<ButtonVariant, string> = {
  default: "khairn-btn",
  primary: "khairn-btn khairn-btn-primary",
  quiet: "khairn-btn khairn-btn-quiet",
  recording: "khairn-btn khairn-btn-recording",
  danger: "khairn-btn khairn-btn-danger",
  "danger-quiet": "khairn-btn khairn-btn-danger-quiet",
};

export function Button({ variant = "default", className = "", children, ...rest }: ButtonProps) {
  return (
    <button type="button" className={`${VARIANT_CLASSES[variant]} ${className}`.trim()} {...rest}>
      {children}
    </button>
  );
}
