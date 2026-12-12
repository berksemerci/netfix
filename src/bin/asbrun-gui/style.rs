//! The app's stylesheet: ink on paper, light and dark.

pub const CSS: &str = r#"
html, body { margin: 0; padding: 0; height: 100%; overflow: hidden; }
* { box-sizing: border-box; }

.app {
  --bg:#E7E3DA; --panel:#F5F3EE; --raise:#EFECE5; --line:#D6D1C6; --text:#141413;
  --muted:#55534E; --faint:#6A6761; --accent:#141413; --accent-fg:#F5F3EE;
  --soft:rgba(20,20,19,.05); --soft2:rgba(20,20,19,.10); --field:#FAF9F6; --hover:#E9E5DD;
  --bar:#B9B4A9; --bar-hi:#141413;
  width: 100%; height: 100vh; display: flex; flex-direction: column; position: relative;
  background: var(--bg); color: var(--text);
  font-family: 'Segoe UI Variable Text', 'Segoe UI', system-ui, -apple-system, 'Ubuntu', 'Cantarell', sans-serif;
  font-size: 14px; line-height: 1.4; overflow: hidden;
}
.app.dark {
  --bg:#0E0E0D; --panel:#181817; --raise:#1F1F1E; --line:#333331; --text:#F1EFEA;
  --muted:#B4B1AA; --faint:#94918A; --accent:#F1EFEA; --accent-fg:#111110;
  --soft:rgba(241,239,234,.07); --soft2:rgba(241,239,234,.14); --field:#121211; --hover:#262624;
  --bar:#5E5C58; --bar-hi:#F1EFEA;
}

a { color: var(--text); text-decoration: underline; cursor: pointer; }
a:hover { color: var(--muted); }
button { font-family: inherit; cursor: pointer; }
input { font-family: inherit; }

/* title bar */
.titlebar { height: 36px; flex: none; display: flex; align-items: center; padding-left: 14px; }
.titlebar .drag { flex: 1; height: 36px; display: flex; align-items: center; gap: 8px; font-size: 13px; font-weight: 600; }
.titlebar .where { font-weight: 400; color: var(--faint); }
.tools { display: flex; gap: 2px; align-items: center; padding-right: 8px; margin-right: 4px; border-right: 1px solid var(--line); height: 20px; }
.tool { width: 36px; height: 30px; border-radius: 8px; border: 1px solid transparent; background: transparent; color: var(--muted); display: flex; align-items: center; justify-content: center; }
.tool:hover { background: var(--hover); color: var(--text); }
.tool.on { background: var(--panel); color: var(--text); border-color: var(--line); }
.wbtn { width: 46px; height: 36px; border: 0; background: transparent; color: var(--muted); display: flex; align-items: center; justify-content: center; }
.wbtn:hover { background: var(--hover); color: var(--text); }
.wbtn.x:hover { background: var(--text); color: var(--panel); }

/* body */
.body { flex: 1; min-height: 0; display: flex; }
.side { width: 196px; flex: none; display: flex; flex-direction: column; padding: 8px; margin: 0 8px 8px 8px;
  background: var(--panel); border: 1px solid var(--line); border-radius: 14px; }
.nav { display: flex; align-items: center; gap: 10px; height: 34px; padding: 0 10px; border-radius: 8px;
  color: var(--muted); font-size: 14px; border: 0; background: transparent; width: 100%; text-align: left; }
.nav:hover { background: var(--hover); color: var(--text); }
.nav.open { color: var(--text); font-weight: 600; }
.nav.on { background: var(--raise); color: var(--text); font-weight: 600; }
.nav.sub { height: 30px; padding-left: 37px; font-size: 13.5px; }
.nav .grow { flex: 1; }
.sidefoot { display: flex; align-items: center; gap: 8px; padding: 10px 10px 2px; font-size: 12px; color: var(--faint); border-top: 1px solid var(--line); }
.dot { width: 7px; height: 7px; border-radius: 99px; background: var(--text); flex: none; }
.dot.busy { background: transparent; border: 1.5px solid var(--text); }

.main { flex: 1; min-width: 0; margin: 0 8px 8px 0; background: var(--panel); border: 1px solid var(--line);
  border-radius: 14px; overflow: hidden; display: flex; flex-direction: column; position: relative; }
.head { display: flex; align-items: flex-end; gap: 10px; padding: 14px 26px 10px; flex: none; }
.head .titles { flex: 1; min-width: 0; }
.head h1 { margin: 0; font-size: 21px; font-weight: 600; }
.head p { margin: 3px 0 0; font-size: 13px; color: var(--muted); }
.content { flex: 1; min-height: 0; overflow-y: auto; padding: 4px 26px 18px; display: flex; flex-direction: column; gap: 12px; }

/* segmented tabs */
.seg { display: flex; gap: 2px; padding: 3px; border-radius: 10px; background: var(--raise); border: 1px solid var(--line); flex: none; }
.seg button { height: 28px; padding: 0 14px; border-radius: 7px; border: 1px solid transparent; background: transparent;
  color: var(--muted); font-size: 13px; font-weight: 600; display: flex; align-items: center; justify-content: center; }
.seg button:hover { color: var(--text); }
.seg button.on { background: var(--panel); color: var(--text); border-color: var(--line); }

/* groups and rows */
.cap { font-size: 12px; font-weight: 600; color: var(--faint); text-transform: uppercase; letter-spacing: .06em; margin: 0 0 8px 4px; }
.caprow { display: flex; align-items: center; gap: 10px; margin: 0 4px 8px; }
.caprow .cap { margin: 0; flex: 1; }
.group { background: var(--raise); border: 1px solid var(--line); border-radius: 12px; overflow: hidden; }
.row { display: flex; align-items: center; gap: 14px; min-height: 44px; padding: 6px 16px; border-top: 1px solid var(--line); }
.row.first, .group > .row:first-child { border-top: 0; }
.row.click:hover { background: var(--hover); }
.row .grow { flex: 1; min-width: 0; }
.lbl { font-size: 14px; }
.sub { font-size: 12.5px; color: var(--muted); margin-top: 1px; }
.val { font-size: 13px; color: var(--muted); }
.adapters .adlist { flex: 1; }
.adapters .addetail { flex: 1.5; }
.adlist .row { cursor: default; }
.adlist .row.sel, .adlist .row.sel:hover { background: var(--soft2); }
.adlist .row.down { opacity: .6; }
.pings { display: flex; align-items: flex-end; gap: 4px; height: 84px; }
.pings .c { flex: 1; min-width: 2px; height: 100%; display: flex; align-items: flex-end; }
.pings .b { width: 100%; border-radius: 3px 3px 0 0; background: var(--bar); }
.pings .b.hi { background: var(--bar-hi); }
.pings .b.lost { height: 0; border-top: 2px dashed var(--faint); border-radius: 0; }
.pings .b.wait { height: 3px; background: var(--soft2); }
.hops .row { gap: 12px; min-height: 36px; font-size: 13px; }
.hops .row.hd { font-size: 12px; color: var(--faint); min-height: 32px; }
.hops .row.dim { color: var(--faint); }
.hops .n { width: 34px; flex: none; }
.hops .a { width: 150px; flex: none; }
.hops .ms { width: 70px; flex: none; text-align: right; }
.bench .row { gap: 12px; min-height: 44px; font-size: 13px; }
.bench .row.hd { font-size: 12px; color: var(--faint); min-height: 32px; }
.bench .n { width: 16px; flex: none; }
.bench .row:not(.hd) { min-height: 52px; }
.bench .who { width: 190px; flex: none; white-space: nowrap; overflow: hidden; }
.bench .who .top { display: flex; align-items: center; gap: 8px; }
.bench .addr { color: var(--faint); font-size: 12px; margin-top: 1px; }
.bench .num { width: 62px; flex: none; text-align: right; }
.bench .num.w { width: 82px; }
.meter { height: 6px; border-radius: 3px; background: var(--soft2); overflow: hidden; }
.meter > div { height: 100%; background: var(--bar-hi); border-radius: 3px; }
.hbar { height: 8px; border-radius: 4px; background: var(--bar); }
.hbar.hi { background: var(--bar-hi); }
.tag.line { background: transparent; border: 1px solid var(--line); }
.switch.sm { width: 32px; height: 18px; }
.switch.sm .knob { top: 3px; left: 3px; width: 12px; height: 12px; }
.switch.sm.on .knob { left: 17px; }
.hostlist .row { gap: 12px; min-height: 42px; }
.hostlist .row.off .lbl, .hostlist .row.off .mono { opacity: .55; }
.hostlist .lock { width: 32px; flex: none; text-align: center; color: var(--faint); }
.iconbtn { width: 22px; height: 22px; flex: none; border: 0; background: transparent; border-radius: 6px; padding: 0; display: flex; align-items: center; justify-content: center; }
.iconbtn:hover { background: var(--hover); }
.devlist .row { gap: 12px; min-height: 42px; font-size: 13px; }
.devlist .row.hd { font-size: 12px; color: var(--faint); min-height: 32px; }
.devlist .row.dim { opacity: .6; }
.devlist .ip { width: 108px; flex: none; }
.devlist .mac { width: 176px; flex: none; display: flex; align-items: center; gap: 6px; }
.devlist .pm { font-size: 11.5px; color: var(--faint); }
.devlist .st { width: 92px; flex: none; text-align: right; }
.ell { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; flex: 0 1 auto; }
.ethtab .row { gap: 12px; min-height: 40px; font-size: 13px; }
.ethtab .row.hd { font-size: 12px; color: var(--faint); min-height: 32px; }
.ethtab .num { width: 130px; flex: none; text-align: right; }
.stat .v.big { font-size: 20px; }
.usage { padding: 14px 16px 10px; }
.usage .bars { display: flex; align-items: flex-end; gap: 4px; height: 120px; }
.usage .bars.labels { height: auto; margin-top: 4px; }
.usage .bar { flex: 1; min-width: 0; height: 100%; display: flex; align-items: flex-end; justify-content: center; }
.usage .bars.labels .bar { height: auto; justify-content: center; font-size: 10.5px; color: var(--faint); }
.usage .fill { width: 100%; max-width: 36px; min-height: 2px; background: var(--text); border-radius: 3px 3px 0 0; }
.hist .row { gap: 12px; font-size: 13px; }
.tag.bad { background: transparent; border: 1px solid var(--line); color: var(--muted); }
.hist .row.click { cursor: pointer; }
.hist .time { width: 44px; flex: none; color: var(--faint); }
.histdetail { white-space: pre-wrap; padding: 10px 16px 12px 72px; font-size: 12px; color: var(--muted); border-top: 1px solid var(--line); }
.apps .row { gap: 12px; font-size: 13px; }
.apps .row.click { cursor: pointer; }
.apps .split { width: 110px; flex: none; text-align: right; }
.conns { padding: 6px 16px 10px 28px; font-size: 12px; color: var(--muted); border-top: 1px solid var(--line); border-bottom: 1px solid var(--line); }
.conns .c { display: flex; gap: 12px; line-height: 22px; }
.conns .a { flex: 1; min-width: 0; }
.conns .x { width: 40px; flex: none; text-align: right; }
.conns .w { width: 110px; flex: none; }
.stat.on { border: 2px solid var(--text); }
.fwlist .row { gap: 12px; font-size: 13px; }
.fwlist, .apps, .hist, .ethtab, .usage, .speedlist { flex-shrink: 0; }
.privlist { flex-shrink: 0; }
.privlist .row { gap: 12px; align-items: flex-start; padding-top: 11px; padding-bottom: 11px; }
.privlist .mark { width: 16px; flex: none; text-align: center; color: var(--faint); font-weight: 600; }
.privlist .mark.bad { color: var(--text); }
.privlist .t { font-size: 13px; font-weight: 600; }
.privlist .d { font-size: 12.5px; color: var(--muted); line-height: 1.5; }
.tag.line.strong { border-color: var(--text); }
.copyable { display: flex; align-items: center; gap: 6px; cursor: default; }
.copyable:hover { color: var(--text); }
.mono { font-family: 'Cascadia Mono', Consolas, 'SF Mono', Menlo, 'DejaVu Sans Mono', monospace; font-size: 12.5px; }
.note { margin: 0; font-size: 12.5px; color: var(--faint); }
.cols { display: flex; gap: 14px; }
.cols > div { flex: 1; min-width: 0; }

/* buttons */
.btn { height: 34px; padding: 0 14px; border-radius: 8px; border: 1px solid var(--line); background: var(--raise);
  color: var(--text); font-size: 13.5px; font-weight: 600; display: flex; align-items: center; gap: 8px; flex: none; }
.btn:hover { background: var(--hover); }
.btn.sm { height: 30px; padding: 0 12px; font-size: 13px; }
.btn.ghost { background: transparent; }
.btn.pri { background: var(--accent); border-color: var(--accent); color: var(--accent-fg); }
.btn.pri:hover { opacity: .9; }
.btn.lg { height: 38px; padding: 0 18px; font-size: 14px; }
.btn.off, .btn.off:hover { opacity: .45; cursor: default; }
.tag { font-size: 12px; font-weight: 600; border-radius: 99px; padding: 2px 9px; background: var(--soft2); }

/* hero band */
.band { display: flex; align-items: center; gap: 14px; padding: 12px 16px; border-radius: 12px; border: 1px solid var(--line); }
.band.soft { background: var(--soft); border-color: transparent; }
.band .grow { flex: 1; min-width: 0; }
.band .t { font-size: 15px; font-weight: 600; }
.band .d { font-size: 13px; color: var(--muted); margin-top: 2px; }

/* stats */
.stats { display: flex; gap: 10px; }
.stat { flex: 1; min-width: 0; background: var(--raise); border: 1px solid var(--line); border-radius: 12px; padding: 12px 14px; }
.stat .k { font-size: 12px; color: var(--muted); }
.stat .v { font-size: 17px; font-weight: 600; margin-top: 3px; white-space: nowrap; overflow: hidden; }
.stat .s { font-size: 12px; color: var(--faint); margin-top: 2px; white-space: nowrap; overflow: hidden; }

/* status marks */
.mark { width: 22px; height: 22px; border-radius: 99px; flex: none; display: flex; align-items: center; justify-content: center; }
.mark.ok { border: 1.5px solid var(--text); }
.mark.bad { background: var(--text); color: var(--panel); font-size: 13px; font-weight: 800; }
.mark.skip { border: 1.5px dashed var(--faint); color: var(--faint); }

/* radio, switch */
.radio { width: 18px; height: 18px; border-radius: 99px; border: 1.5px solid var(--faint); flex: none; }
.radio.on { border: 5px solid var(--text); }
.switch { width: 40px; height: 22px; border-radius: 99px; background: var(--bar); position: relative; flex: none; border: 0; padding: 0; }
.switch.on { background: var(--text); }
.switch .knob { position: absolute; top: 3px; left: 3px; width: 16px; height: 16px; border-radius: 99px; background: var(--panel); }
.switch.on .knob { left: 21px; }

/* form */
.field { display: flex; flex-direction: column; gap: 6px; }
.field .l { font-size: 13px; font-weight: 600; }
.field input, .search input { height: 34px; border: 1px solid var(--line); border-radius: 8px; background: var(--field);
  color: var(--text); padding: 7px 12px; line-height: 18px; font-size: 14px; width: 100%; }
.field.err input { border-color: var(--text); border-width: 2px; }
.field .h { font-size: 12.5px; color: var(--muted); }
.field .e { font-size: 12.5px; font-weight: 600; }
.formcard { background: var(--raise); border: 1px solid var(--line); border-radius: 12px; padding: 16px; display: flex; flex-direction: column; gap: 14px; }
.formcard.dim { opacity: .5; }
.actions { display: flex; align-items: center; gap: 10px; }
.actions .grow { flex: 1; font-size: 13px; color: var(--muted); }
.search { display: flex; align-items: center; gap: 8px; width: 210px; }

/* pre / output */
pre.out { margin: 0; padding: 12px 14px; border-radius: 8px; background: var(--field); border: 1px solid var(--line);
  color: var(--muted); white-space: pre-wrap; line-height: 1.5; font-size: 12px; overflow-x: hidden; }

/* charts */
.chart { display: flex; gap: 5px; height: 96px; }
.chart .c { flex: 1; display: flex; flex-direction: column; align-items: center; gap: 5px; justify-content: flex-end; }
.chart .b { width: 100%; border-radius: 4px; background: var(--bar); }
.chart .b.best { background: var(--bar-hi); }
.chart .b.you { background: var(--bar-hi); opacity: .45; border: 1.5px solid var(--bar-hi); }
.chart .n { font-size: 11px; color: var(--faint); }
.chart .n.hi { color: var(--text); font-weight: 600; }
.legend { display: flex; gap: 16px; font-size: 12px; color: var(--muted); margin-top: 10px; }
.legend span { display: flex; align-items: center; gap: 6px; }
.sw { width: 9px; height: 9px; border-radius: 2px; background: var(--bar-hi); }
.sw.you { opacity: .45; border: 1px solid var(--bar-hi); }
.chips { display: flex; flex-wrap: wrap; gap: 6px; }
.chip { font-size: 12px; padding: 3px 8px; border-radius: 6px; border: 1px solid var(--line); color: var(--muted); }
.chip.best { background: var(--text); color: var(--panel); border-color: var(--text); font-weight: 600; }
.chip.you { border: 1.5px solid var(--text); color: var(--text); font-weight: 600; }

/* empty / soon */
.empty { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; text-align: center; gap: 8px; padding: 24px; color: var(--muted); }
.empty .t { font-size: 16px; font-weight: 600; color: var(--text); }
.soonlist { display: flex; flex-direction: column; gap: 4px; margin-top: 6px; font-size: 13px; }

/* toast */
.toast { position: absolute; right: 20px; bottom: 20px; display: flex; align-items: center; gap: 12px; padding: 10px 14px 10px 10px;
  border-radius: 10px; background: var(--text); color: var(--panel); font-size: 13.5px; max-width: 460px; }
.toast .i { width: 22px; height: 22px; border-radius: 99px; background: var(--panel); color: var(--text); flex: none;
  display: flex; align-items: center; justify-content: center; font-weight: 800; font-size: 13px; }
.toast a { color: var(--panel); font-weight: 600; }

/* window edges (resize) */
.edge { position: absolute; z-index: 10; }
.edge.edge-n { top: 0; left: 6px; right: 6px; height: 4px; cursor: ns-resize; }
.edge.edge-s { bottom: 0; left: 6px; right: 6px; height: 5px; cursor: ns-resize; }
.edge.edge-w { left: 0; top: 6px; bottom: 6px; width: 5px; cursor: ew-resize; }
.edge.edge-e { right: 0; top: 6px; bottom: 6px; width: 5px; cursor: ew-resize; }
.edge.edge-nw { left: 0; top: 0; width: 8px; height: 8px; cursor: nwse-resize; }
.edge.edge-ne { right: 0; top: 0; width: 8px; height: 8px; cursor: nesw-resize; }
.edge.edge-sw { left: 0; bottom: 0; width: 8px; height: 8px; cursor: nesw-resize; }
.edge.edge-se { right: 0; bottom: 0; width: 10px; height: 10px; cursor: nwse-resize; }

/* locked screen */
.locked { flex: 1; display: flex; align-items: center; justify-content: center; padding: 24px; }
.locked .card { width: 440px; background: var(--panel); border: 1px solid var(--line); border-radius: 14px; padding: 26px; display: flex; flex-direction: column; gap: 10px; align-items: center; text-align: center; }
.locked .t { font-size: 19px; font-weight: 600; }
.locked .d { font-size: 13.5px; color: var(--muted); }
.locked .r { font-size: 12.5px; font-family: 'Cascadia Mono', Consolas, monospace; color: var(--text); }
"#;
