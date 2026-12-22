import type {
  CreatePortalProfile,
  PortalProfile,
} from "@landscape-router/types/api/schemas";
export const example = {
  probe: {
    request: {
      method: "GET",
      url: "http://connectivity.example.com/generate_204",
    },
    online: { t: "status", code: 204 },
    login_required: { t: "status", code: 302 },
  },
  login: [
    {
      name: "login",
      request: {
        method: "POST",
        url: "https://portal.example.com/login",
        body: {
          t: "form",
          fields: { username: "${username}", password: "${password}" },
        },
      },
    },
  ],
};

export function workflow({
  probe,
  login,
  keepalive,
  logout,
}: CreatePortalProfile) {
  return { probe, login, keepalive, logout };
}

// Exclude server-managed identity and version when sharing or copying a profile.
export function portableProfile(profile: PortalProfile): CreatePortalProfile {
  return { name: profile.name, remark: profile.remark, ...workflow(profile) };
}

export function parseWorkflow(value: unknown): ReturnType<typeof workflow> {
  if (
    !value ||
    typeof value !== "object" ||
    !("probe" in value) ||
    !("login" in value) ||
    !Array.isArray(value.login) ||
    Object.keys(value).some(
      (key) => !["probe", "login", "keepalive", "logout"].includes(key),
    )
  )
    throw new Error();
  // The server validates each step and its template references.
  return workflow(value as CreatePortalProfile);
}

export function parseProfile(text: string): CreatePortalProfile {
  const { name, remark, ...steps } = JSON.parse(text);
  if (
    typeof name !== "string" ||
    (remark != null && typeof remark !== "string")
  )
    throw new Error();
  return { name, remark, ...parseWorkflow(steps) };
}
