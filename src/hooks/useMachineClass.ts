import { useEffect, useState } from "react";
import { commands, type MachineProfile } from "@/bindings";
import { machineClass, type MachineClass } from "@/lib/models/machine";
import { useSettings } from "./useSettings";

// Asked once per launch, as soon as this module loads (setup's first
// screen), so the pick doesn't change under the person's eyes.
let profile: Promise<MachineProfile | null> | null = null;
const loadProfile = () =>
  (profile ??= commands
    .machineProfile()
    .then((r) => (r.status === "ok" ? r.data : null))
    .catch(() => null));
void loadProfile();

/** This computer's class for the default speech model; null until known
 * (or when it can't be read: the catalog's picks stand then). */
export const useMachineClass = (): MachineClass | null => {
  const { getSetting } = useSettings();
  const cpuOnly = getSetting("transcribe_accelerator") === "cpu";
  const [p, setP] = useState<MachineProfile | null>(null);
  useEffect(() => {
    let live = true;
    void loadProfile().then((v) => live && setP(v));
    return () => {
      live = false;
    };
  }, []);
  return p ? machineClass(p, cpuOnly) : null;
};
