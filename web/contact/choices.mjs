// What can be picked on the contact page. The names are those in the e-mail; the page has its own, in ../content/contact.mjs.
export const KINDS = {
  bug: { name: "Bug", color: "#c8323c" }, look: { name: "Look and feel", color: "#6a3df0" }, idea: { name: "Idea", color: "#a14f00" },
  question: { name: "Question", color: "#1769c2" }, privacy: { name: "Privacy", color: "#0b7d5b" }, other: { name: "Something else", color: "#57506e" },
};
export const PLACES = {
  island: "Island", dock: "Dock", center: "Control center", bar: "Top bar", search: "Search", switcher: "Alt + Tab", files: "Files", desktop: "Windows and desktop", widgets: "Widgets",
  shots: "Screenshots", drop: "uDrop", viewer: "Ultra View and Ultra Text", tidy: "Optimization", modes: "Modes and behaviour", vpn: "VPN", discord: "Discord", settings: "Settings and setup", site: "This website", other: "Somewhere else",
};
export const OFTEN = { always: "Every time", sometimes: "Sometimes", once: "It happened once" };
export const SYSTEMS = { w11: "Windows 11", w10: "Windows 10", unsure: "Not sure" };
export const LIMITS = { textMin: 10, text: 5000, pictures: 4, picture: 2_500_000 };
