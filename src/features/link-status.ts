import type { Link, Port } from "../backend/remote";

export const KINDS: Record<Port["kind"], string> = { ethernet: "Ethernet", wifi: "Wi-Fi" };

/** A paired device's state in words. The dot only repeats them. */
export function linkStatus(link: Link): [tone: string, text: string] {
  switch (link.phase) {
    case "connected": return ["good", link.via ? `Connected, ${KINDS[link.via.kind]}` : "Connected"];
    case "connecting": return ["busy", "Connecting"];
    case "reconnecting": return ["busy", "Reconnecting"];
    case "removed": return ["bad", "Pairing was removed on the device"];
    case "searching": return ["none", "No answer yet"];
  }
}
