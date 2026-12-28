import { inventory } from '../../services/deviceBodies'
import { used, MiB, libraryLimit } from '../../core/deviceBodies'
import { open, db, queue, inset, theme, toast } from '../../services/store'
import { diagnostics } from '../../core/diagnostics'
import { fs, local } from '../../services/media'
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
  },
  onShow() {
    this.setData({ theme: theme(), count: db.state.photos.length, queued: queue().length })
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
  quick() {
    open('quick')
  },
})
