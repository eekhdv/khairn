import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { Switch } from "./Switch";

describe("Switch", () => {
  it("exposes role=switch with aria-checked and toggles value on click", () => {
    const onChange = vi.fn();
    render(<Switch checked={true} aria-label="Floating notes" onChange={onChange} />);

    const toggle = screen.getByRole("switch", { name: "Floating notes" });
    expect(toggle).toHaveAttribute("aria-checked", "true");

    fireEvent.click(toggle);
    expect(onChange).toHaveBeenCalledWith(false);
  });

  it("ignores clicks when disabled", () => {
    const onChange = vi.fn();
    render(<Switch checked={false} disabled={true} aria-label="Disabled switch" onChange={onChange} />);

    const toggle = screen.getByRole("switch", { name: "Disabled switch" });
    expect(toggle).toBeDisabled();
    fireEvent.click(toggle);
    expect(onChange).not.toHaveBeenCalled();
  });
});
