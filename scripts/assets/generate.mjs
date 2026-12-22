import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import * as logo from "./logo.mjs";
import { bannerSvg } from "./banner.mjs";
import * as content from "./content.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..");

function write(relative, content) {
  const target = join(root, relative);
  mkdirSync(dirname(target), { recursive: true });
  writeFileSync(target, content);
}

write("branding/logo/symbol.svg", logo.symbolSvg("light"));
write("branding/logo/symbol-dark.svg", logo.symbolSvg("dark"));
write("branding/logo/symbol-mono.svg", logo.monoSvg("#14201A", "monochrome"));
write("branding/logo/symbol-mono-white.svg", logo.monoSvg("#FFFFFF", "monochrome white"));
write("branding/logo/logo-horizontal.svg", logo.horizontalSvg("light"));
write("branding/logo/logo-horizontal-dark.svg", logo.horizontalSvg("dark"));
write("branding/logo/logo-horizontal-mono.svg", logo.horizontalMonoSvg("#14201A"));
write("branding/logo/favicon.svg", logo.faviconSvg());
write("branding/logo/icon-1024.svg", logo.iconSvg());

write("docs/assets/banner-light.svg", bannerSvg("light"));
write("docs/assets/banner-dark.svg", bannerSvg("dark"));

write("docs/assets/divider.svg", content.dividerSvg());
write("docs/assets/divider-dock.svg", content.dividerDockSvg());
for (const [name, badge] of Object.entries(content.BADGES)) {
  write(`docs/assets/badge-${name}.svg`, content.badgeSvg(badge));
}
for (const card of content.CARDS) {
  write(`docs/assets/${card.file}.svg`, content.cardSvg(card));
}
write("docs/assets/dock-magnify.svg", content.dockMagnifySvg());
write("docs/assets/architecture.svg", content.architectureSvg());
write("docs/assets/roadmap-timeline.svg", content.timelineSvg());
write("docs/assets/install-steps.svg", content.installSvg());
