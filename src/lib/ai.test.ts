import { describe, expect, it } from "vitest";
import { cleanClientId, isClientIdShape } from "./ai";

describe("GitHub Client ID input", () => {
  it("removes whitespace and accidental quotes", () => {
    for (const raw of [
      "Ov23liAbCdEf123456",
      "  Ov23liAbCdEf123456\n",
      '"Ov23liAbCdEf123456"',
      "'Ov23liAbCdEf123456'",
      " “Ov23liAbCdEf123456” ",
      '`"Ov23liAbCdEf123456"`',
    ])
      expect(cleanClientId(raw)).toBe("Ov23liAbCdEf123456");
  });
  it("only accepts Client ID shaped values", () => {
    expect(isClientIdShape("Iv1.abcdef0123456789")).toBe(true);
    expect(isClientIdShape(cleanClientId('""'))).toBe(false);
    expect(isClientIdShape("two words here")).toBe(false);
    expect(isClientIdShape("short")).toBe(false);
  });
});
