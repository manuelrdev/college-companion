import { describe, expect, it } from "vitest";
import { AVATAR_MAX_BYTES, centerSquare, isAvatarDataUrl } from "./avatar";

describe("profile picture helpers", () => {
  it("center-crops landscape, portrait, and square images", () => {
    expect(centerSquare(400, 200)).toEqual({ sx: 100, sy: 0, side: 200 });
    expect(centerSquare(200, 401)).toEqual({ sx: 0, sy: 100, side: 200 });
    expect(centerSquare(192, 192)).toEqual({ sx: 0, sy: 0, side: 192 });
  });
  it("accepts only small PNG, JPEG, or WebP data URLs", () => {
    expect(isAvatarDataUrl("data:image/png;base64,iVBORw0KGgo=")).toBe(true);
    expect(isAvatarDataUrl("data:image/jpeg;base64,/9j/4AAQ")).toBe(true);
    expect(isAvatarDataUrl("data:image/webp;base64,UklGRg==")).toBe(true);
    expect(isAvatarDataUrl("data:image/svg+xml;base64,PHN2Zz4=")).toBe(false);
    expect(isAvatarDataUrl("https://example.com/me.png")).toBe(false);
    expect(
      isAvatarDataUrl(`data:image/png;base64,${"A".repeat(AVATAR_MAX_BYTES)}`),
    ).toBe(false);
  });
});
