<script setup>
import { withBase } from 'vitepress'

const guides = [
  {
    title: 'Your first task', link: '/getting-started.html',
    detail: 'Pick a program, pass arguments and watch its first lines of output.',
    icon: 'M3 4h18v13H3z M8 21h8 M12 17v4 M10 8l5 2.5-5 2.5z'
  },
  {
    title: 'Command line', link: '/command-line.html',
    detail: 'Control tasks over SSH, follow logs and use JSON in scripts.',
    icon: 'M4 5l7 7-7 7 M13 19h8'
  },
  {
    title: 'Background daemon', link: '/background-service.html',
    detail: 'Start at login and keep schedules active when you quit the desktop app.',
    icon: 'M2 12h4l4-9 4 18 4-9h4'
  },
  {
    title: 'Logs and history', link: '/logs.html',
    detail: 'Find saved logs, follow live output and configure file rotation.',
    icon: 'M5 3h14v18H5z M9 8h6 M9 12h6 M9 16h4'
  },
  {
    title: 'Updates and recovery', link: '/notifications-and-updates.html',
    detail: 'Choose the right installer and check which processes reconnected.',
    icon: 'M3 11a9 9 0 1 1 2.5 7 M3 4v7h7 M12 7v5l3 2'
  },
  {
    title: 'Local API', link: '/api.html',
    detail: 'Connect your tools to the daemon over HTTP and WebSocket.',
    icon: 'M7 7l-5 5 5 5 M17 7l5 5-5 5 M14 4l-4 16'
  }
]
</script>

<template>
  <main class="welcome">
    <section class="intro">
      <div class="pitch">
        <p class="eyebrow">Process manager</p>
        <h1>Run your apps <br>from the desktop <br>or <span>terminal.</span></h1>
        <p class="lead">Save a command once. Start it from the Labalaba dashboard, follow its logs over SSH, or put it on a schedule.</p>
        <div class="actions">
          <a class="primary" :href="withBase('/installation.html')">Install Labalaba <span aria-hidden="true">→</span></a>
          <a :href="withBase('/command-line.html')">Explore the CLI</a>
        </div>
        <p class="platforms">Windows · Linux · macOS</p>
      </div>
      <div class="demo">
        <img :src="withBase('/dashboard-dark.png')" alt="Sample dashboard with three running tasks and a stopped daily report" width="900" height="602">
        <div class="terminal">
          <div><span aria-hidden="true">$ </span>labalaba-cli status</div>
          <samp>4 total, <b>3 running</b>, 1 stopped, 0 crashed</samp>
        </div>
      </div>
    </section>

    <section class="guides" aria-labelledby="topics">
      <h2 id="topics">Browse the guides</h2>
      <div class="grid">
        <a v-for="guide in guides" :key="guide.link" :href="withBase(guide.link)">
          <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <path :d="guide.icon" />
          </svg>
          <h3>{{ guide.title }}</h3>
          <p>{{ guide.detail }}</p>
        </a>
      </div>
      <div class="help">
        <h2>Need help?</h2>
        <a :href="withBase('/troubleshooting.html')">Troubleshooting</a>
        <a :href="withBase('/faq.html')">FAQ</a>
        <a href="https://github.com/rizquuula/Labalaba/issues">GitHub issues ↗</a>
      </div>
    </section>
  </main>
</template>

<style scoped>
.welcome {
  margin: auto;
  max-width: 1200px;
  padding: 0 48px;
}
.intro {
  display: grid;
  grid-template-columns: 1fr 1.1fr;
  align-items: center;
  gap: 5%;
  padding: 84px 0;
}
.eyebrow {
  display: flex;
  align-items: center;
  gap: 10px;
  font: 600 13px/1.5 var(--vp-font-family-mono);
  text-transform: uppercase;
  letter-spacing: .1em;
  color: var(--vp-c-brand-1);
}
.eyebrow::before {
  content: '';
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #14b586;
  box-shadow: 0 0 0 4px #14b58620;
}
h1 {
  font-size: clamp(40px, 4.8vw, 61px);
  font-weight: 730;
  letter-spacing: -.055em;
  line-height: 1.055;
  margin: 18px 0;
}
h1 span { color: var(--vp-c-brand-1); }
.lead {
  max-width: 420px;
  color: var(--vp-c-text-2);
  font-size: 18px;
  line-height: 1.6;
}
.actions { display: flex; gap: 12px; margin: 26px 0 14px; }
.actions a {
  display: inline-flex;
  gap: 12px;
  align-items: center;
  justify-content: center;
  border: 1px solid var(--vp-c-divider);
  padding: 10px 18px;
  border-radius: 9px;
  font-size: 15px;
  font-weight: 600;
}
.actions span { font-size: 20px; }
.actions a:hover { background: var(--vp-c-bg-soft); }
.actions .primary { background: var(--vp-c-brand-3); color: white; border-color: transparent; }
.actions .primary:hover { background: #3449bd; }
.platforms { color: var(--vp-c-text-2); font-size: 13px; }
.demo { position: relative; padding: 0 4% 8% 0; isolation: isolate; }
.demo::before {
  content: '';
  position: absolute;
  inset: -10% -6%;
  z-index: -1;
  background:
    radial-gradient(circle, #7c8ed13d 1px, transparent 1.4px) 0 0/16px 16px,
    radial-gradient(ellipse at top left, #4cddee42, transparent 65%),
    radial-gradient(ellipse at bottom right, #a585ff70, transparent 65%);
  mask-image: radial-gradient(ellipse, black 50%, transparent 75%);
}
.demo img {
  width: 100%;
  border-radius: 14px;
  box-shadow: 0 20px 48px -15px #22285560;
  border: 1px solid #ffffff30;
}
.terminal {
  position: absolute;
  bottom: 0;
  right: 0;
  font: 500 clamp(11px, 1.12vw, 14px)/1.8 var(--vp-font-family-mono);
  padding: 15px 21px;
  background: #171c2c;
  color: #f0f5ff;
  border: 1px solid #ffffff38;
  border-radius: 11px;
  box-shadow: 0 14px 36px -10px #171c2c66;
}
samp { font: inherit; color: #c5cfe1; }
.terminal span { color: #81dce8; }
.terminal b { color: #69dfac; font-weight: 500; }
.guides { padding: 38px 0 58px; border-top: 1px solid var(--vp-c-divider); }
h2 { font-size: 26px; font-weight: 670; line-height: 1.25; letter-spacing: -.035em; }
.grid { margin-top: 24px; display: grid; grid-template-columns: repeat(3, 1fr); gap: 16px; }
.grid a {
  padding: 24px;
  border: 1px solid var(--vp-c-divider);
  border-radius: 14px;
  transition: border-color .15s, background .15s;
}
.grid a:hover { border-color: var(--vp-c-brand-1); background: var(--vp-c-bg-soft); }
.grid svg { color: var(--vp-c-brand-1); }
h3 { margin: 18px 0 6px; font-size: 18px; font-weight: 630; letter-spacing: -.02em; }
.grid p { line-height: 1.6; color: var(--vp-c-text-2); font-size: 15px; }
.help { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 24px; margin-top: 36px; }
.help h2 { font-size: 18px; }
.help a { color: var(--vp-c-brand-1); font-size: 15px; font-weight: 550; }
.help a:hover { text-decoration: underline; }
@media (max-width: 959px) {
  .intro { grid-template-columns: 1fr; padding: 48px 0; gap: 42px; }
  .demo, .pitch { width: 100%; max-width: 570px; margin: auto; }
  h1 { font-size: clamp(38px, 7vw, 52px); }
  h1 br { display: none; }
  .lead { max-width: none; }
  .terminal { font-size: clamp(10px, 2.5vw, 14px); padding: 10px 14px; }
  .grid { grid-template-columns: repeat(2, 1fr); }
}
@media (max-width: 640px) {
  .welcome { padding: 0 24px; }
  .intro { padding: 36px 0 44px; }
  .lead { font-size: 16px; }
  .grid { grid-template-columns: 1fr; gap: 12px; }
  .grid a { padding: 20px; }
  .grid svg { float: left; margin-right: 12px; }
  h3 { margin: 0 0 12px; }
  .actions { gap: 8px; flex-wrap: wrap; }
  .actions a { padding: 9px 12px; font-size: 14px; gap: 6px; }
  .help h2 { width: 100%; }
}
</style>
