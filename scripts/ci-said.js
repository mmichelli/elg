// osascript -l JavaScript scripts/ci-said.js SCREEN: what VoiceOver is told about each control in Elg's window.
function run([screen]) {
  const app = Application("System Events").processes.byName("Elg");
  const pressed = ["AXButton", "AXMenuButton", "AXPopUpButton", "AXCheckBox", "AXTextField", "AXTextArea"];
  // The Mac's own to name: the window's three buttons, and the parts of a scroll bar.
  const theMacs = ["AXCloseButton", "AXMinimizeButton", "AXFullScreenButton", "AXZoomButton", "AXIncrementArrow", "AXDecrementArrow", "AXIncrementPage", "AXDecrementPage"];
  const attempt = (ask) => { try { return ask() || ""; } catch (e) { return ""; } };
  const told = (one, what) => attempt(() => one.attributes.byName(what).value());
  const inside = (one) => attempt(() => one.uiElements());
  // A name of its own, that of the label beside it, or the words inside it.
  const name = (one) => told(one, "AXTitle") || told(one, "AXDescription")
    || attempt(() => told(one.attributes.byName("AXTitleUIElement").value(), "AXValue"))
    || (inside(one) || []).map((part) => told(part, "AXValue") || told(part, "AXTitle") || told(part, "AXDescription")).join(" ").trim()
    || told(one, "AXPlaceholderValue");
  const lines = [];
  let unnamed = 0;
  for (const window of app.windows()) {
    for (const one of window.entireContents()) {
      const role = attempt(() => one.role());
      if (!pressed.includes(role) || theMacs.includes(attempt(() => one.subrole()))) continue;
      const said = String(name(one)).trim();
      if (!said) unnamed++;
      const more = said ? "" : ` holds ${(inside(one) || []).map((part) => `${told(part, "AXRole")} (${attempt(() => part.attributes.name().join(" "))})`).join(", ") || "nothing"}`;
      lines.push(`  ${screen} | ${role} | ${said} | ${told(one, "AXHelp")}${more}`);
    }
  }
  return `${screen}: ${lines.length} controls, ${unnamed} without a name\n${lines.join("\n")}`;
}
