import { inset, ds, Tap } from '../../services/store'
Component({
  options: { styleIsolation: 'apply-shared' },
  properties: { active: String, count: Number },
  data: { bottom: inset().bottom, destination: '' },
  methods: {
    go(e: Tap) {
      const page = ds(e).page
      if (page === this.data.active || this.data.destination) return
      this.setData({ destination: page }, () => {
        wx.redirectTo({
          url: '/pages/' + page + '/' + page,
          fail: () => this.setData({ destination: '' }),
        })
      })
    },
  },
})
