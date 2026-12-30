import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { NotchedSlider } from "./NotchedSlider";

const GRACE_OPTIONS = [
  { value: 15, label: "15s" },
  { value: 20, label: "20s" },
  { value: 30, label: "30s" },
  { value: 0, label: "Off" },
];

describe("NotchedSlider", () => {
  it("selects clicked detent and supports arrow-key navigation", () => {
    const onChange = vi.fn();
    render(
      <NotchedSlider
        value={20}
        options={GRACE_OPTIONS}
        ariaLabel="Auto-stop grace period"
        onChange={onChange}
      />,
    );

    expect(screen.getByRole("radio", { name: "20s" })).toHaveAttribute("aria-checked", "true");
    fireEvent.click(screen.getByRole("radio", { name: "Off" }));
    expect(onChange).toHaveBeenCalledWith(0);

    const group = screen.getByRole("radiogroup", { name: "Auto-stop grace period" });
    fireEvent.keyDown(group, { key: "ArrowRight" });
    expect(onChange).toHaveBeenCalledWith(30);
    fireEvent.keyDown(group, { key: "ArrowLeft" });
    expect(onChange).toHaveBeenCalledWith(15);
  });
});
