"use strict";
/* Nova, the Ultra Labs mascot: a violet otter with a teal scarf, drawn in parts that move by themselves.
   To replace the drawing, keep the names of the groups; nova.css moves them and holds their pivots. */
const NOVA = {
  tail: `<path fill="#5d3f80" d="M560 1292C380 1296 214 1230 214 1068C214 950 300 872 372 875C402 879 406 908 386 924C350 950 333 985 340 1030C350 1100 420 1130 510 1112Z"/>
    <path class="n" fill="#472b66" d="M548 1283C400 1284 245 1235 225 1105C262 1200 390 1240 500 1212L560 1190Z"/>`,
  back: `<path fill="#55377a" d="M860 1215C900 1150 960 1060 992 1090C1010 1150 985 1200 958 1230L1000 1242C1036 1258 1042 1298 1008 1298L852 1298C822 1292 818 1262 802 1240Z"/>
    <path class="l" d="M890 1249C920 1230 965 1230 1003 1244M942 1270C952 1277 956 1286 954 1297M985 1264C996 1273 1000 1284 998 1296"/>`,
  body: `<path fill="#725399" d="M612 868C578 935 502 1000 497 1095C494 1165 525 1220 556 1252L730 1240C800 1245 850 1230 880 1210C945 1180 985 1140 992 1088C1005 1050 1011 1010 1006 960L1022 860Z"/>
    <path class="n" fill="#55377a" d="M868 1212C918 1165 955 1085 961 1010L1000 990C1003 1040 995 1070 985 1092C975 1140 930 1185 868 1212Z"/>
    <path class="n" fill="#e1bba2" d="M790 940C745 1000 700 1060 700 1095C730 1130 742 1180 735 1229C790 1236 838 1228 868 1210C922 1165 964 1085 962 1012L930 940Z"/>
    <path class="n" fill="#f8e4ce" d="M800 960C765 1010 702 1068 702 1095C728 1125 742 1155 740 1183C800 1200 860 1190 900 1158C940 1110 964 1060 961 1020C945 1050 905 1046 900 1012L908 968Z"/>
    <path class="l" d="M646 1071C706 1081 736 1130 735 1176C734 1210 726 1230 718 1244"/>
    <path fill="#725399" d="M556 1250C538 1290 545 1302 575 1302L712 1302C746 1302 746 1270 728 1252C704 1236 640 1234 604 1249"/>
    <path class="l" d="M632 1273C642 1280 646 1290 643 1301M676 1267C690 1276 699 1287 697 1300"/>`,
  scarf: `<path fill="#279387" d="M928 930C922 970 915 1000 912 1018C935 1030 975 1022 992 1018C997 990 996 955 989 920Z"/>
    <path fill="#37a39b" d="M592 838C584 855 587 869 600 875C700 915 850 947 935 940C970 935 1010 915 1025 900L1032 840Z"/>
    <path fill="#37a39b" d="M932 882C946 860 984 855 994 870C1000 890 992 920 970 929C950 936 932 938 924 931C932 914 938 898 932 882Z"/>`,
  skull: `<path fill="#725399" d="M476 487C440 474 399 490 397 530C394 566 420 583 455 578"/><path class="n" fill="#34163c" d="M464 524C440 508 416 520 425 538C438 532 446 548 456 562Z"/>
    <path fill="#725399" d="M1140 373C1165 358 1204 370 1205 410C1205 436 1195 450 1183 456"/><path class="n" fill="#34163c" d="M1158 402C1176 388 1186 398 1180 408C1172 412 1172 424 1170 434Z"/>
    <path fill="#795b9f" d="M845 225C975 225 1080 285 1145 380C1175 430 1188 490 1214 545C1250 610 1238 680 1180 745C1110 825 990 872 880 872C770 872 620 850 545 808C470 765 435 690 442 600C447 545 465 510 475 470C515 320 670 225 845 225Z"/>
    <path class="n" fill="#e1bba2" d="M828 558C840 526 872 511 905 511C940 511 965 526 980 552C1010 572 1050 580 1100 571C1160 570 1203 610 1201 665C1190 742 1130 798 1040 835C980 858 930 863 880 863C760 862 640 838 570 798C535 775 520 730 530 695C540 655 580 632 625 636C700 645 770 610 828 558Z"/>
    <path class="n" fill="#fae7d2" d="M828 558C840 526 872 511 905 511C940 511 965 526 980 552C1010 572 1050 580 1100 571C1160 570 1203 610 1200 650C1186 722 1120 768 1040 799C970 822 900 829 850 828C740 825 620 798 560 764C535 750 522 722 530 695C540 655 580 632 625 636C700 645 770 610 828 558Z"/>`,
  eyes: `<ellipse class="n" fill="#34163c" cx="667" cy="526" rx="107" ry="114"/><ellipse class="n" fill="#34163c" cx="1055" cy="476" rx="84" ry="105" transform="rotate(-9 1055 476)"/>
    <g clip-path="url(#ID-l)"><path class="n" fill="#fbfaf9" d="M540 420H800V650H540Z"/><g class="n-gaze"><ellipse class="n" fill="#52326a" cx="693" cy="538" rx="83" ry="91"/><path class="n" fill="#190e1f" d="M612 520C615 420 770 420 775 520C770 545 762 560 752 552C745 600 665 610 652 556C635 575 612 560 612 520Z"/><circle class="n" fill="#fff" cx="659" cy="494" r="21"/><circle class="n" fill="#fff" cx="677" cy="516" r="6"/><circle class="n" fill="#e6c3d8" cx="658" cy="600" r="7"/></g></g>
    <g clip-path="url(#ID-r)"><path class="n" fill="#fbfaf9" d="M950 370H1160V600H950Z"/><g class="n-gaze"><ellipse class="n" fill="#52326a" cx="1041" cy="483" rx="66" ry="92" transform="rotate(-8 1041 483)"/><path class="n" fill="#190e1f" d="M976 470C975 370 1090 375 1104 480C1104 505 1098 512 1086 500C1085 550 1040 560 1020 535C1005 545 985 525 976 470Z"/><circle class="n" fill="#fff" cx="1008" cy="450" r="18"/><circle class="n" fill="#fff" cx="1022" cy="470" r="5"/><circle class="n" fill="#e6c3d8" cx="1075" cy="541" r="7"/></g></g>
    <g class="n-lids"><g clip-path="url(#ID-lo)"><path class="n-lid" fill="#795b9f" d="M530 -80H800V402C740 425 610 425 530 402Z"/></g><g clip-path="url(#ID-ro)"><path class="n-lid" fill="#795b9f" d="M940 -110H1170V362C1110 385 1000 385 940 362Z"/></g></g>
    <path class="l n-glad" d="M583 560C610 480 725 480 752 560M985 505C1005 425 1095 420 1125 490"/>`,
  brows: `<path class="n" fill="#34163c" d="M615 372C622 345 650 325 676 327C693 331 693 346 680 347C655 348 640 358 627 371C619 377 612 378 615 372Z"/><path class="n" fill="#34163c" d="M973 313C969 298 985 290 1000 291C1022 294 1037 308 1040 321C1038 328 1030 325 1022 320C1008 312 995 311 985 313C978 315 974 316 973 313Z"/>`,
  mouth: `<g class="n-open"><path fill="#351424" d="M812 662C825 720 850 762 895 762C940 762 960 715 971 655C945 662 925 648 909 630C885 662 845 670 812 662Z"/><g clip-path="url(#ID-m)"><ellipse class="n" fill="#d7615e" cx="884" cy="736" rx="56" ry="46"/><ellipse class="n" fill="#ed827a" cx="878" cy="747" rx="56" ry="40"/></g></g>
    <path class="l" d="M909 595L909 628M789 652C815 672 882 670 909 628C935 664 988 670 1004 630M786 657C786 650 790 646 797 646"/>`,
  nose: `<path class="n" fill="#34163c" d="M837 555C838 530 880 520 910 521C945 523 967 540 964 562C958 590 925 604 895 603C862 600 838 582 837 555Z"/><ellipse class="n" fill="#e8bd8e" cx="876" cy="545" rx="13" ry="7" transform="rotate(-20 876 545)"/>`,
  whiskers: `<path class="w" d="M390 700C480 660 600 638 713 643M428 777C500 720 600 680 698 658M501 828C560 760 630 700 710 673"/><path class="w" d="M1047 594C1120 572 1210 566 1293 577M1058 608C1140 606 1220 628 1291 664M1056 628C1130 646 1190 680 1242 728"/>`,
  /** Paws on an edge, only where she looks over one. */
  grip: `<path fill="#6f4f94" d="M500 1140L496 850C494 812 520 795 545 806C556 784 594 782 606 803C632 790 664 808 660 846L654 1140ZM1010 1140L1006 850C1004 812 1030 795 1055 806C1066 784 1104 782 1116 803C1142 790 1174 808 1170 846L1164 1140Z"/><path class="l" d="M546 808C543 822 545 834 551 842M606 805C603 819 605 832 611 840M1056 808C1053 822 1055 834 1061 842M1116 805C1113 819 1115 832 1121 840"/>`,
  left: `<path fill="#6f4f94" d="M636 906C650 896 672 880 686 862C664 840 670 798 692 786C700 778 712 780 718 783C730 768 756 772 766 786C785 787 786 804 782 813C800 812 808 830 805 850C800 930 790 1020 690 1016C655 1014 625 1000 615 972"/>
    <path class="n" fill="#55377a" d="M622 984C690 1010 760 985 797 905C790 975 755 1010 690 1009C660 1008 635 998 622 984Z"/><path class="l" d="M700 795C697 803 699 812 705 817M730 786C728 798 731 808 737 814M772 806C767 812 766 820 769 827"/>`,
  /** Behind the body, so that the raised arm on the right stays joined to it. */
  shoulder: `<path fill="#6f4f94" d="M940 900C990 872 1040 874 1062 906C1080 940 1062 985 1015 990L940 990Z"/>`,
  right: `<path fill="#6f4f94" d="M1028 908C1026 940 1015 970 1010 990C1080 1005 1140 960 1137 890L1135 858C1166 830 1172 790 1164 765C1156 750 1146 752 1139 757C1126 740 1104 740 1098 756C1080 752 1064 765 1068 790C1044 800 1030 830 1040 862"/>
    <path class="n" fill="#55377a" d="M1020 940C1060 955 1105 935 1130 895C1130 950 1080 992 1018 984Z"/><path class="l" d="M1068 790C1071 798 1077 802 1083 803M1098 756C1096 772 1100 784 1110 791M1137 757C1134 768 1137 780 1143 785M1135 858C1128 863 1120 865 1110 865"/>`,
};
/** Clips: the whites of the eyes, the eyes with their rims and the open mouth. */
const NOVA_CLIPS = [["l", '<ellipse cx="673" cy="535" rx="104" ry="103"/>'], ["r", '<ellipse cx="1054" cy="485" rx="80" ry="95" transform="rotate(-8 1054 485)"/>'], ["lo", '<ellipse cx="667" cy="526" rx="110" ry="117"/>'], ["ro", '<ellipse cx="1055" cy="476" rx="87" ry="108" transform="rotate(-9 1055 476)"/>'], ["m", '<path d="M812 662C825 720 850 762 895 762C940 762 960 715 971 655C945 662 925 648 909 630C885 662 845 670 812 662Z"/>']];

/** Moods: `hello` waves, `wait` looks around, `cheer` jumps, `shy` peeks, `lost` found nothing. `head` leaves the body out. */
function nova(mood, head = false) {
  const id = "nova" + (nova.count = (nova.count ?? 0) + 1), g = (name, ...inner) => `<g class="n-${name}">${inner.map(p => NOVA[p] ?? p).join("")}</g>`;
  const face = g("head", "skull", g("eyes", "eyes"), g("brows", "brows"), g("mouth", "mouth"), "nose", g("whiskers", "whiskers"));
  const defs = `<defs>${NOVA_CLIPS.map(([n, s]) => `<clipPath id="ID-${n}">${s}</clipPath>`).join("")}</defs>`;
  const art = head ? face + g("grip", "grip") : g("ground", '<path class="n" fill="#34163c" d="M330 1300C500 1290 940 1290 1092 1300C1094 1306 1090 1309 1080 1309C900 1322 520 1320 345 1308C332 1306 326 1303 330 1300Z"/>')
    + g("all", g("tail", "tail"), g("back", "back"), g("body", "body"), g("scarf", "scarf"), face, g("left", "left"), g("right", "right"));
  const e = el("span", { class: `nova ${mood}${head ? " only-head" : ""}`, "data-id": `nova-${mood}`, "aria-hidden": "true" });
  e.innerHTML = `<svg viewBox="${head ? "370 200 950 700" : "180 170 1140 1160"}">${(defs + art).replaceAll("ID-", id + "-")}</svg>`;
  return e;
}

/** All that are on the page look at the pointer; after a while without it they look around by themselves. */
addEventListener("pointermove", e => {
  clearTimeout(nova.rest);
  nova.rest = setTimeout(() => document.querySelectorAll(".nova").forEach(n => n.classList.remove("sees")), 2500);
  if (nova.next) return;
  nova.next = requestAnimationFrame(() => {
    nova.next = 0;
    for (const n of document.querySelectorAll(".nova")) {
      const r = n.getBoundingClientRect(), side = n.closest(".flip") ? -1 : 1, x = e.clientX - r.left - r.width * .6, y = e.clientY - r.top - r.height * .35, far = Math.hypot(x, y) || 1, much = Math.min(1, far / 160);
      n.style.setProperty("--gx", (x / far * much * side).toFixed(2));
      n.style.setProperty("--gy", (y / far * much).toFixed(2));
      n.classList.add("sees");
    }
  });
});

/** Now and then she looks into the settings window from its edge, where nothing can be clicked, and hides when the pointer comes near. */
const visits = {
  start() {
    clearTimeout(this.timer);
    this.timer = setTimeout(() => this.come(), 20000 + Math.random() * 20000);
    addEventListener("pointermove", e => {
      const r = this.guest?.getBoundingClientRect();
      if (r && e.clientX > r.left - 50 && e.clientX < r.right + 50 && e.clientY > r.top - 50 && e.clientY < r.bottom + 50) this.leave();
    });
    // The page under her may be about to change.
    for (const what of ["pointerdown", "wheel", "keydown"]) addEventListener(what, () => this.leave(), { passive: true });
  },
  /** Free places: the right edge and the lower edge of the page, then the lower edge of the sidebar. */
  places() {
    const main = document.querySelector("main").getBoundingClientRect(), side = $("side").getBoundingClientRect(), out = [];
    const taken = [...document.querySelectorAll("#page > div > *, #nav > *, .nova")].map(e => e.getBoundingClientRect());
    const free = (x, y, w, h) => !taken.some(r => r.right > x && r.left < x + w && r.bottom > y && r.top < y + h);
    for (let y = main.top + 60; y <= main.bottom - 100; y += 20) if (free(main.right - 90, y, 90, 96)) out.push(["right", y]);
    for (let x = main.left + 20; x < main.right - 220; x += 60) if (free(x, main.bottom - 112, 120, 112)) out.push(["bottom", x]);
    if (free(side.left + 40, side.bottom - 112, 120, 112)) out.push(["bottom", side.left + 40]);
    // The edges get the same chance however many places each has.
    const edges = ["right", "bottom"].map(e => out.filter(p => p[0] === e)).filter(l => l.length);
    return edges[Math.floor(Math.random() * edges.length)];
  },
  come() {
    this.timer = setTimeout(() => this.come(), 90000 + Math.random() * 120000);
    if (this.guest || val("mascot") === "0" || document.hidden || !document.hasFocus() || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const spots = this.places();
    if (!spots) return;
    const [edge, at] = spots[Math.floor(Math.random() * spots.length)];
    const guest = this.guest = el("div", { id: "guest", class: edge + (edge === "right" ? " flip" : ""), style: edge === "right" ? `top:${at}px` : `left:${at}px` }, nova("shy", true));
    document.body.append(guest);
    guest.offsetWidth;
    guest.classList.add("in");
    this.stay = setTimeout(() => this.leave(), 7000);
  },
  leave() {
    const guest = this.guest;
    if (!guest) return;
    this.guest = null;
    clearTimeout(this.stay);
    guest.classList.remove("in");
    guest.classList.add("out");
    setTimeout(() => guest.remove(), 700);
  },
};
