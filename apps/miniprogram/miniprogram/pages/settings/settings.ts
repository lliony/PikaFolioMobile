import { inventory } from '../../services/deviceBodies'
import { used, MiB, libraryLimit } from '../../core/deviceBodies'
import { open, db, queue, inset, theme, toast } from '../../services/store'
import { diagnostics } from '../../core/diagnostics'
import { fs, local } from '../../services/media'
import { usageConfigure, usageDelete, usageStatus } from '../../services/usage'
let usageTimer: number | undefined
function clearUsageTimer() {
  if (usageTimer !== undefined) clearTimeout(usageTimer)
  usageTimer = undefined
}
Page({
  data: {
    ...inset(),
    theme: theme(),
    count: db.state.photos.length,
    queued: 0,
    installed: 0,
    custom: 0,
    percent: 0,
    space: '0.00',
    usage: usageStatus(),
    usageDeleted: false,
  },
  onShow() {
    this.setData({ theme: theme(), count: db.state.photos.length, queued: queue().length })
    this.syncUsage()
    try {
      const rows = inventory(),
        custom = rows.filter((b) => b.isCustom).length
      this.setData({
        installed: rows.length - custom,
        custom,
        percent: (100 * used(rows)) / libraryLimit,
        space: (used(rows) / MiB).toFixed(2),
      })
    } catch {
      toast('设备索引异常，已保留原文件')
    }
  },
  onHide() {
    clearUsageTimer()
  },
  onUnload() {
    clearUsageTimer()
  },
  syncUsage() {
    clearUsageTimer()
    const prev = this.data.usage
    const next = usageStatus()
    const deleted = prev.deleting && !next.deleting ? true : this.data.usageDeleted
    this.setData({ usage: next, usageDeleted: deleted })
    if (next.revoking || next.deleting) {
      usageTimer = setTimeout(() => this.syncUsage(), 1800) as unknown as number
    }
  },
  toggleUsageBasic(e: WechatMiniprogram.CustomEvent<{ value: boolean }>) {
    const basic = !!e.detail.value
    const next = usageConfigure(basic, basic && this.data.usage.features)
    this.setData({ usage: next, usageDeleted: false })
    this.syncUsage()
  },
  toggleUsageFeatures(e: WechatMiniprogram.CustomEvent<{ value: boolean }>) {
    if (!this.data.usage.basic) return
    const next = usageConfigure(true, !!e.detail.value)
    this.setData({ usage: next, usageDeleted: false })
    this.syncUsage()
  },
  deleteUsage() {
    wx.showModal({
      title: '删除已上报数据？',
      content: '将关闭使用统计，撤销上报授权并请求服务器删除本设备已上报的统计记录。',
      confirmText: '删除',
      success: (r) => {
        if (!r.confirm) return
        const next = usageDelete()
        this.setData({ usage: next, usageDeleted: false })
        this.syncUsage()
      },
    })
  },
  toggle() {
    db.state.dark = !db.state.dark
    db.save()
    this.setData({ theme: theme() })
  },
  clean() {
    const dir = local('exports')
    let n = 0
    try {
      if (fs.readdirSync(wx.env.USER_DATA_PATH).includes('exports'))
        for (const f of fs.readdirSync(dir)) {
          fs.unlinkSync(dir + '/' + f)
          n++
        }
      const used = [
        db.state.style,
        ...db.state.presets.map((p) => p.style),
        ...db.state.photos.map((p) => p.override),
      ].map((t) => t?.png)
      for (const f of fs.readdirSync(wx.env.USER_DATA_PATH))
        if (/^mark-\d+\.png$/.test(f) && !used.includes(local(f))) {
          fs.unlinkSync(local(f))
          n++
        }
      toast('已清理 ' + n + ' 个缓存文件')
    } catch {
      toast('部分文件未能清理')
    }
  },
  copy() {
    wx.setClipboardData({
      data: diagnostics({ count: this.data.count, queue: queue().length, dark: db.state.dark }),
      fail: () => toast('复制失败，请重试'),
    })
  },
  manage() {
    open('devices')
  },
})
