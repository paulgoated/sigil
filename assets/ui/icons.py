"""Draws icons.png (all icons in white, 12 per row) with Chrome. Order = `enum Icon` in src/icons.rs."""
import pathlib, subprocess, sys, tempfile
L = lambda d, w=2.2: f'<path d="{d}" fill="none" stroke="#fff" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"/>'
F = lambda d, w=0: f'<path d="{d}" fill="#fff" fill-rule="evenodd" stroke="#fff" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round"/>'
C = lambda x, y, r, w=2.2: f'<circle cx="{x}" cy="{y}" r="{r}" fill="none" stroke="#fff" stroke-width="{w}"/>'
D = lambda x, y, r: f'<circle cx="{x}" cy="{y}" r="{r}" fill="#fff"/>'
HEART = "M12 20.2S3.5 15.3 3.5 9.2A4.7 4.7 0 0 1 12 6.5a4.7 4.7 0 0 1 8.5 2.7c0 6.1-8.5 11-8.5 11z"
REPEAT = "M4 11V9.5A3.5 3.5 0 0 1 7.5 6H20M17.3 3.3 20 6l-2.7 2.7M20 13v1.5a3.5 3.5 0 0 1-3.5 3.5H4M6.7 20.7 4 18l2.7-2.7"
SPEAKER = F("M4 9.5v5h3.5L12 18.5V5.500L7.500 9.500z", 2)
NOTE = F("M16.650 6.800V12a1.750 1.750 0 1 1-1.300-1.690V9.100l-2.500 .650v3.350a1.750 1.750 0 1 1-1.300-1.690V7.950a.6.6 0 0 1 .450-.580l3.900-1.150a.6.6 0 0 1 .750.580z")
ICONS = dict(
 Play=F("M8 6v12l10-6z", 2.8),
 Pause=F("M7.300 4.500h1.200a1.700 1.700 0 0 1 1.700 1.700v11.600a1.700 1.700 0 0 1-1.700 1.700H7.300a1.700 1.700 0 0 1-1.700-1.700V6.200a1.700 1.700 0 0 1 1.700-1.700zM15.500 4.500h1.200a1.700 1.700 0 0 1 1.700 1.700v11.600a1.700 1.700 0 0 1-1.700 1.700h-1.200a1.700 1.700 0 0 1-1.700-1.700V6.200a1.700 1.700 0 0 1 1.700-1.700z"),
 Previous=F("M20 7.800v8.400L13.900 12zM11.200 7.800v8.400L5.100 12z", 2.2), Next=F("M4 7.800v8.400l6.100-4.200zM12.800 7.800v8.400l6.100-4.200z", 2.2),
 Shuffle=L("M3 7h3.200c1.500 0 2.800.7 3.700 1.900l4.200 6.200A4.500 4.500 0 0 0 17.800 17H21M3 17h3.200c1.500 0 2.800-.7 3.700-1.900l.5-.8M13.600 9.700l.5-.8A4.500 4.500 0 0 1 17.800 7H21M18.500 4.300 21.200 7l-2.700 2.700M18.500 14.300l2.700 2.700-2.700 2.700"),
 Repeat=L(REPEAT), RepeatOne=L(REPEAT + "M11.200 10.900l1.300-.8v4.200"),
 Volume=SPEAKER + L("M15.700 9a4.200 4.200 0 0 1 0 6M18.300 6.300a8 8 0 0 1 0 11.400"), VolumeMuted=SPEAKER + L("M16 9.500l5 5M21 9.500l-5 5"),
 Search=C(10.5, 10.5, 6.5) + L("M15.500 15.500l5 5"), SearchFilled=C(10.5, 10.5, 6.5, 3.1) + L("M15.500 15.500l5 5", 3.1),
 Home=L("M11 3.900 4.500 9.300A2.600 2.600 0 0 0 3.500 11.300V17.500a3 3 0 0 0 3 3H9V16a2 2 0 0 1 2-2h2a2 2 0 0 1 2 2v4.500h2.500a3 3 0 0 0 3-3v-6.200a2.600 2.600 0 0 0-1-2L13 3.900a1.600 1.600 0 0 0-2 0z", 2),
 HomeFilled=F("M11 3.500 4 9.300a2.600 2.600 0 0 0-1 2V18a3 3 0 0 0 3 3h2.500a1 1 0 0 0 1-1v-3.700a1.500 1.500 0 0 1 1.500-1.500h2a1.500 1.500 0 0 1 1.500 1.500V20a1 1 0 0 0 1 1H18a3 3 0 0 0 3-3v-6.700a2.600 2.600 0 0 0-1-2l-7-5.800a1.600 1.600 0 0 0-2 0z"),
 Note=D(7.5, 17.5, 2.8) + D(16.5, 15.5, 2.8) + L("M9.400 17V6.500l9-2V15", 2.4),
 Heart=L(HEART), HeartFilled=F(HEART, 2.2), Plus=L("M12 5v14M5 12h14", 2.4), Check=L("M5 12.500l4.500 4.500L19 7.500", 2.8),
 Back=L("M15 5l-7 7 7 7", 2.6), Forward=L("M9 5l7 7-7 7", 2.6), Down=L("M6 9.500l6 6 6-6", 2.6),
 More=D(5.3, 12, 2.1) + D(12, 12, 2.1) + D(18.7, 12, 2.1),
 Settings=L("M4 7.500h8M17 7.500h3M4 16.500h3M12 16.500h8") + C(14.5, 7.5, 2.5) + C(9.5, 16.5, 2.5),
 Sliders=L("M6 3.500v7M6 16.500v4M12 3.500v2M12 11.500v9M18 3.500v8M18 17.500v3") + C(6, 13.5, 2.3) + C(12, 8.5, 2.3) + C(18, 14.5, 2.3),
 Queue=L("M9 6.500h11M9 12h11M9 17.500h11", 2.3) + D(4.6, 6.5, 1.5) + D(4.6, 12, 1.5) + D(4.6, 17.5, 1.5),
 Lyrics=L("M7 4h10a3.500 3.500 0 0 1 3.500 3.500v6A3.500 3.500 0 0 1 17 17h-4l-4 3.500V17H7a3.500 3.500 0 0 1-3.500-3.500v-6A3.500 3.500 0 0 1 7 4zM8 8.700h8M8 12.500h5"),
 MiniPlayer='<rect x="3.500" y="5" width="17" height="14" rx="3" fill="none" stroke="#fff" stroke-width="2.200"/><rect x="11.500" y="11.500" width="6" height="4.500" rx="1.200" fill="#fff"/>',
 Pin=L("M9 4h6M10 4v5l-3 4h10l-3-4V4M12 13v7"), Sort=L("M4 7h16M4 12h10M4 17h5"),
 Library=L("M10 3.500h7.500a3 3 0 0 1 3 3V14a3 3 0 0 1-3 3H10a3 3 0 0 1-3-3V6.500a3 3 0 0 1 3-3zM3.500 7.500V17A3.500 3.500 0 0 0 7 20.500h9.500", 2) + NOTE,
 Folder=L("M3.500 8A2.500 2.500 0 0 1 6 5.500h3.200l2.300 2.500H18a2.500 2.500 0 0 1 2.500 2.500V16a2.500 2.500 0 0 1-2.500 2.500H6A2.500 2.500 0 0 1 3.500 16z"),
 Disk=C(12, 12, 8.5) + D(12, 12, 2.6),
 Minimize=L("M6 12h12"), Maximize='<rect x="6" y="6" width="12" height="12" rx="2.800" fill="none" stroke="#fff" stroke-width="2.200"/>',
 Restore=L("M9.500 6h6A2.500 2.500 0 0 1 18 8.500v6M8.500 9H13a2 2 0 0 1 2 2v4.500a2 2 0 0 1-2 2H8.500a2 2 0 0 1-2-2V11a2 2 0 0 1 2-2z"),
 Close=L("M6.500 6.500l11 11M17.500 6.500l-11 11", 2.4), Clock=C(12, 12, 8.5) + L("M12 7.500V12l3 2"),
 Moon=L("M19.500 14.500A8 8 0 0 1 9.500 4.500a8 8 0 1 0 10 10z"), Reset=L("M5 5v4.500h4.500M5.300 9.500A7.500 7.500 0 1 1 4.500 13"),
 Sparkle=F("M12 3.500l2 6.500 6.500 2-6.500 2-2 6.500-2-6.500-6.500-2 6.500-2z", 1.4),
 Gauge=L("M5.500 18.500a9 9 0 1 1 13 0M12 13l4-4.500") + D(12, 13.5, 1.8), Wave=L("M4 10v4M8 6.500v11M12 9v6M16 4.500v15M20 10v4", 2.4),
 Expand=L("M4 9V6.500A2.500 2.500 0 0 1 6.500 4H9M15 4h2.500A2.500 2.500 0 0 1 20 6.500V9M20 15v2.500a2.500 2.500 0 0 1-2.500 2.500H15M9 20H6.500A2.500 2.500 0 0 1 4 17.500V15", 2.4),
 Download=L("M12 4v11M7.500 11l4.500 4.500 4.500-4.500M5 20h14"),
)
if __name__ == "__main__":
    here = pathlib.Path(__file__).parent; rows = -(-len(ICONS) // 12)
    cells = "".join(f'<svg viewBox="-2.400 -2.400 28.800 28.800" style="position:absolute;left:{i%12*96}px;top:{i//12*96}px" width="96" height="96">{s}</svg>' for i, s in enumerate(ICONS.values()))
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as t:
        h = pathlib.Path(t) / "i.html"; h.write_text(f'<body style="margin:0">{cells}', encoding="utf-8")
        subprocess.run([r"C:\Program Files\Google\Chrome\Application\chrome.exe", "--headless=new", "--default-background-color=00000000", "--hide-scrollbars", f"--user-data-dir={t}/p", f"--window-size=1152,{rows*96}", f"--screenshot={here/'icons.png'}", h.as_uri()], capture_output=True, timeout=50)
    print(len(ICONS), rows, ", ".join(ICONS))
