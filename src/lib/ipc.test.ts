import { expect, it } from "vitest";
import { camelArgs } from "./ipc";

it("converts top-level snake_case keys to camelCase and leaves values alone", () => {
  expect(camelArgs({ new_name: "a_b", policy_name: "rename", path: "x", plans: [{ is_dir: 1 }] })).toEqual({
    newName: "a_b",
    policyName: "rename",
    path: "x",
    plans: [{ is_dir: 1 }],
  });
});
