import { create } from "zustand";
import type { Progress } from "../types";

export interface Device {
  addr: string;
  name: string;
  connected: boolean;
}

interface S {
  devices: Device[];
  transfer: (Progress & { label: string; done: boolean }) | null;
  upsert: (d: Device) => void;
  setTransfer: (t: S["transfer"]) => void;
}

export const useDevices = create<S>((set) => ({
  devices: [],
  transfer: null,
  upsert: (d) => set((s) => ({ devices: s.devices.some((x) => x.addr === d.addr) ? s.devices.map((x) => (x.addr === d.addr ? { ...x, ...d } : x)) : [...s.devices, d] })),
  setTransfer: (transfer) => set({ transfer }),
}));

/** Friendly name from an mDNS full name like `adb-PIXEL9-x4k2._adb-tls-connect._tcp.local.` */
export function deviceName(full: string): string {
  const m = /^adb-([^-._]+)/.exec(full);
  return m ? m[1] : full.split(".")[0];
}
