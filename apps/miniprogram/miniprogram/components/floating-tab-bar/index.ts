import { inset, ds, Tap } from '../../services/store'
Component({
  options: { styleIsolation: 'apply-shared' },
  properties: { active: String, count: Number },
  data: { bottom: inset().bottom, destination: '' },
  methods: {
    go(e: Tap) {
      const page = ds(e).page
      if (page === this.data.active || this.data.destination) return
      const url = page === 'color' ? '/pages/export/export?studio=color' : '/pages/' + page + '/' + page
      this.setData({ destination: page }, () => {
        wx.redirectTo({
          url,
          fail: () => this.setData({ destination: '' }),
        })
      })
    },
  },
})
