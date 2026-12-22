import { describe, it, expect } from "vitest";
import {
  example,
  parseProfile,
  parseWorkflow,
  portableProfile,
} from "./portal_profile";

describe("Portal profiles", () => {
  it("round-trips the workflow without binding data or server-managed fields", () => {
    const template = { name: "Office", remark: "Guest network", ...example };
    const original = parseProfile(JSON.stringify(template));
    const saved = {
      ...original,
      id: "server-id",
      update_at: 5,
      credentials: { password: "private" },
      dns_servers: ["192.0.2.1"],
    };
    expect(JSON.parse(JSON.stringify(portableProfile(saved)))).toEqual(
      template,
    );
    expect(parseProfile(JSON.stringify(portableProfile(saved)))).toEqual(
      original,
    );
  });

  it("rejects inline credentials, WAN scheduling and server fields on import", () => {
    for (const key of [
      "credentials",
      "enable",
      "interval_secs",
      "dns_servers",
      "profile_id",
      "update_at",
      "id",
    ]) {
      expect(() =>
        parseProfile(JSON.stringify({ name: "Office", ...example, [key]: 1 })),
      ).toThrow();
    }
    expect(() => parseWorkflow({ probe: example.probe })).toThrow();
  });
});
