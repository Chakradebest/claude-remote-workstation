import type { DeviceKind } from "../core/model";

/** Drawings that all stand on the same line, y = 72, so devices share one shelf. */
const ART: Record<DeviceKind, React.ReactNode> = {
  desktop: <><rect className="body" x="8" y="14" width="66" height="44" rx="4" /><rect className="screen" x="12" y="18" width="58" height="36" rx="1.5" /><path className="body" d="M35 58h12v10h8v4H27v-4h8z" /><rect className="body" x="82" y="20" width="24" height="52" rx="3" /><path className="line" d="M88 28h12M88 34h12" /><circle className="light" cx="94" cy="62" r="2" /></>,
  laptop: <><rect className="body" x="24" y="20" width="72" height="46" rx="4" /><rect className="screen" x="29" y="25" width="62" height="37" rx="1.5" /><path className="body" d="M12 66h96v2a4 4 0 0 1-4 4H16a4 4 0 0 1-4-4z" /></>,
  chromebook: <><rect className="body" x="14" y="24" width="64" height="42" rx="6" /><rect className="screen" x="20" y="30" width="52" height="31" rx="1.5" /><path className="body" d="M6 66h80v2a4 4 0 0 1-4 4H10a4 4 0 0 1-4-4z" /><path className="line" d="M86 69h8" /><rect className="body" x="94" y="60" width="22" height="12" rx="2.5" /><path className="line" d="M99 66h4M107 66h4" /></>,
  stick: <><rect className="body" x="26" y="58" width="50" height="14" rx="4" /><path className="body" d="M76 61h10v8H76z" /><circle className="light" cx="34" cy="65" r="1.6" /><rect className="body" x="94" y="26" width="14" height="46" rx="6" /><circle className="line" cx="101" cy="37" r="3.6" /><path className="line" d="M99 48h4M99 54h4" /></>,
  phone: <><rect className="body" x="44" y="12" width="32" height="60" rx="6" /><rect className="screen" x="48" y="18" width="24" height="46" rx="1.5" /><path className="line" d="M57 68h6" /></>,
  router: <><path className="line" d="M30 54V26M90 54V26" /><rect className="body" x="16" y="52" width="88" height="20" rx="5" /><circle className="light" cx="28" cy="62" r="2" /><path className="line" d="M38 62h6M50 62h6M80 62h12" /></>,
  server: <><rect className="body" x="32" y="16" width="56" height="18" rx="3" /><rect className="body" x="32" y="35" width="56" height="18" rx="3" /><rect className="body" x="32" y="54" width="56" height="18" rx="3" /><circle className="light" cx="41" cy="25" r="2" /><circle className="light" cx="41" cy="44" r="2" /><circle className="light" cx="41" cy="63" r="2" /><path className="line" d="M64 25h16M64 44h16M64 63h16" /></>,
  other: <><rect className="body" x="32" y="36" width="56" height="36" rx="5" /><path className="line" d="M42 48h14M42 56h22" /><circle className="light" cx="78" cy="62" r="2" /></>,
};
export const DeviceArt = ({ kind }: { kind: DeviceKind }) => (
  <svg className="device-art" viewBox="0 0 120 72" aria-hidden>{ART[kind]}</svg>
);
