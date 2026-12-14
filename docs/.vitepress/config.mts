import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vitepress'

const repo = 'https://github.com/rizquuula/Labalaba'
const base = '/Labalaba/'

export default defineConfig({
  lang: 'en-US',
  title: 'Labalaba',
  description: 'Run and monitor local processes on Windows, Linux and macOS with the Labalaba desktop app and CLI.',
  srcDir: 'en',
  base,
  vite: { publicDir: fileURLToPath(new URL('../../assets', import.meta.url)) },
  head: [
    ['link', { rel: 'icon', href: base + 'favicon/favicon.ico' }],
    ['meta', { property: 'og:image', content: 'https://rizquuula.github.io/Labalaba/dashboard-dark.png' }]
  ],
  sitemap: { hostname: 'https://rizquuula.github.io' + base },
  themeConfig: {
    logo: '/labalaba-logo.jpg',
    nav: [
      { text: 'Guide', link: '/getting-started' },
      { text: 'CLI', link: '/command-line' },
      { text: 'API', link: '/api' },
      { text: 'Releases', link: repo + '/releases' }
    ],
    socialLinks: [{ icon: 'github', link: repo }],
    search: { provider: 'local' },
    editLink: { pattern: repo + '/edit/main/docs/en/:path', text: 'Edit this page on GitHub' },
    outline: { label: 'On this page', level: 2 },
    sidebar: [
      {
        text: 'Start here',
        items: [
          { text: 'Overview', link: '/README' },
          { text: 'Installation', link: '/installation' },
          { text: 'Your first task', link: '/getting-started' },
          { text: 'Command line', link: '/command-line' }
        ]
      },
      {
        text: 'Manage tasks',
        items: [
          { text: 'Create a task', link: '/creating-tasks' },
          { text: 'Controls and metrics', link: '/managing-tasks' },
          { text: 'Logs', link: '/logs' },
          { text: 'Windows elevation', link: '/admin-elevation' }
        ]
      },
      {
        text: 'Automation',
        items: [
          { text: 'Background daemon', link: '/background-service' },
          { text: 'Auto-restart', link: '/auto-restart' },
          { text: 'Cron schedules', link: '/scheduling' },
          { text: 'Startup order and delays', link: '/dependencies' }
        ]
      },
      {
        text: 'Administration',
        items: [
          { text: 'Settings', link: '/settings' },
          { text: 'Configuration files', link: '/configuration-files' },
          { text: 'Updates and recovery', link: '/notifications-and-updates' },
          { text: 'Troubleshooting', link: '/troubleshooting' },
          { text: 'FAQ', link: '/faq' }
        ]
      },
      {
        text: 'Developers',
        items: [
          { text: 'Local API', link: '/api' },
          { text: 'Build and contribute', link: '/development' }
        ]
      }
    ],
    footer: {
      message: 'Released under the MIT License.',
      copyright: 'Copyright © 2026 Muhammad Razif Rizqullah'
    }
  }
})
