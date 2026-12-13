// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ProfileFields } from "./ProfileFields";
import { defaultProfile } from "../../lib/contracts";

const cropped = "data:image/jpeg;base64,/9j/4AAQcropped";
vi.mock("../../lib/avatar", async (original) => ({
  ...(await original<typeof import("../../lib/avatar")>()),
  avatarFromFile: vi.fn(async () => cropped),
}));

describe("profile picture picker", () => {
  it("shows the initial, then stores the cropped photo", async () => {
    const onChange = vi.fn();
    const { container } = render(
      <ProfileFields
        value={{ ...defaultProfile, name: "Ada" }}
        onChange={onChange}
      />,
    );
    expect(container.querySelector(".avatar-preview")?.textContent).toBe("A");
    expect(screen.queryByRole("button", { name: /remove/i })).toBeNull();
    await userEvent.upload(
      screen.getByLabelText("Profile picture file"),
      new File(["x"], "me.png", { type: "image/png" }),
    );
    expect(onChange).toHaveBeenCalledWith(
      expect.objectContaining({ name: "Ada", avatarDataUrl: cropped }),
    );
  });
  it("previews an existing photo and removes it", async () => {
    const onChange = vi.fn();
    const { container } = render(
      <ProfileFields
        value={{ ...defaultProfile, name: "Ada", avatarDataUrl: cropped }}
        onChange={onChange}
      />,
    );
    expect(
      container.querySelector(".avatar-preview img")?.getAttribute("src"),
    ).toBe(cropped);
    await userEvent.click(
      screen.getByRole("button", { name: /change photo/i }),
    );
    await userEvent.click(screen.getByRole("button", { name: /remove/i }));
    expect(onChange).toHaveBeenLastCalledWith(
      expect.objectContaining({ avatarDataUrl: "" }),
    );
  });
});
