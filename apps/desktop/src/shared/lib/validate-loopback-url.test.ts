import { describe, expect, it } from "vitest";
import { isLoopbackEndpoint } from "./validate-loopback-url";

describe("isLoopbackEndpoint", () => {
  it("accepts explicit loopback IPv4, IPv6, and absolute unix sockets", () => {
    expect(isLoopbackEndpoint("http://127.0.0.1:11434")).toBe(true);
    expect(isLoopbackEndpoint("http://[::1]:8080")).toBe(true);
    expect(isLoopbackEndpoint("unix:///run/khairn/ollama.sock")).toBe(true);
  });

  it("rejects cloud, LAN, and hostname endpoints", () => {
    expect(isLoopbackEndpoint("https://api.openai.com")).toBe(false);
    expect(isLoopbackEndpoint("http://192.168.1.10:11434")).toBe(false);
    expect(isLoopbackEndpoint("http://localhost:11434")).toBe(false);
  });
});
