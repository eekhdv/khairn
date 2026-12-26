import type { ButtonHTMLAttributes, ReactNode } from "react";

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: "default" | "primary" | "quiet";
  children: ReactNode;
}

export function Button({ variant = "default", className = "", children, ...rest }: ButtonProps) {
  const variantClass =
    variant === "primary"
      ? "khairn-btn khairn-btn-primary"
      : variant === "quiet"
        ? "khairn-btn khairn-btn-quiet"
        : "khairn-btn";
  return (
    <button type="button" className={`${variantClass} ${className}`.trim()} {...rest}>
      {children}
    </button>
  );
}
