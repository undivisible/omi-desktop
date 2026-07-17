// Unit tests for auth module — JWT parsing and claim extraction.
import { describe, expect, it } from "bun:test";
import { decodeJwtClaims } from "../src/auth";

// Helper: create a fake JWT with the given payload (no real signature).
function fakeJwt(payload: Record<string, unknown>): string {
  const header = btoa(JSON.stringify({ alg: "RS256", kid: "test-key", typ: "JWT" }));
  const body = btoa(JSON.stringify(payload));
  const sig = btoa("fake-signature");
  return `${header}.${body}.${sig}`;
}

describe("decodeJwtClaims", () => {
  it("extracts string and number claims from a valid JWT", () => {
    const token = fakeJwt({
      iss: "https://securetoken.google.com/test-project",
      aud: "test-project",
      exp: 9999999999,
      iat: 1000000000,
      sub: "user123",
      user_id: "user123",
      email: "test@example.com",
      name: "Test User",
    });
    const claims = decodeJwtClaims(token);
    expect(claims["iss"]).toBe("https://securetoken.google.com/test-project");
    expect(claims["aud"]).toBe("test-project");
    expect(claims["exp"]).toBe("9999999999");
    expect(claims["user_id"]).toBe("user123");
    expect(claims["email"]).toBe("test@example.com");
    expect(claims["name"]).toBe("Test User");
  });

  it("returns empty object for a malformed token", () => {
    expect(decodeJwtClaims("not-a-jwt")).toEqual({});
    expect(decodeJwtClaims("a.b")).toEqual({});
    expect(decodeJwtClaims("")).toEqual({});
  });

  it("returns empty object when payload is not valid JSON", () => {
    const header = btoa(JSON.stringify({ alg: "RS256" }));
    const badPayload = btoa("not-json");
    expect(decodeJwtClaims(`${header}.${badPayload}.sig`)).toEqual({});
  });
});
