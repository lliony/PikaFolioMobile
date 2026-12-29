import {
  UsageController,
  UsageFeature,
  UsageHttp,
  UsageStatus,
  defaultRandomHex,
} from '../core/usage'

const STORAGE_KEY = 'pika.usage.v1'

const http: UsageHttp = {
  post(url, bearer, body) {
    return new Promise((resolve, reject) => {
      if (typeof wx === 'undefined' || typeof wx.request !== 'function') {
        reject(new Error('wx.request unavailable'))
        return
      }
      wx.request({
        url,
        method: 'POST',
        data: body as Record<string, unknown>,
        header: {
          'content-type': 'application/json',
          Authorization: 'Bearer ' + bearer,
        },
        dataType: 'json',
        timeout: 10000,
        success: (res) => {
          let data: unknown = res.data
          if (typeof data === 'string') {
            try {
              data = JSON.parse(data)
            } catch {
              data = null
            }
          }
          resolve({ statusCode: res.statusCode, data })
        },
        fail: (err) => reject(err),
      })
    })
  },
}

function readAnonymousDeviceInfo(): { device?: string; osVersion?: string } {
  try {
    if (typeof wx !== 'undefined' && typeof wx.getDeviceInfo === 'function') {
      const info = wx.getDeviceInfo()
      return {
        device: typeof info?.model === 'string' ? info.model : undefined,
        osVersion: typeof info?.system === 'string' ? info.system : undefined,
      }
    }
  } catch {}
  return {}
}

const deviceInfo = readAnonymousDeviceInfo()

const controller = new UsageController({
  storage: {
    load: () => {
      try {
        const value = wx.getStorageSync(STORAGE_KEY)
        return typeof value === 'string' && value ? value : undefined
      } catch {
        return undefined
      }
    },
    save: (raw) => {
      try {
        wx.setStorageSync(STORAGE_KEY, raw)
        return true
      } catch {
        return false
      }
    },
  },
  http,
  randomHex: defaultRandomHex,
  device: deviceInfo.device,
  osVersion: deviceInfo.osVersion,
})

let toneEpoch = -1
const toneMarked = new Set<string>()

export function usageStatus(): UsageStatus {
  return controller.status()
}

export function usageReady(): UsageStatus {
  return controller.ready()
}

export function usageActive(): UsageStatus {
  return controller.active()
}

export function usageConfigure(basic: boolean, features: boolean): UsageStatus {
  return controller.configure(basic, features)
}

export function usageDelete(): UsageStatus {
  return controller.requestDelete()
}

export function usageMark(feature: UsageFeature, category?: string): UsageStatus {
  return controller.mark(feature, category)
}

export function usageMarkTone(sessionKey: string): void {
  const epoch = controller.epoch()
  if (epoch !== toneEpoch) {
    toneEpoch = epoch
    toneMarked.clear()
  }
  if (!controller.status().features || toneMarked.has(sessionKey)) return
  toneMarked.add(sessionKey)
  controller.mark('tone')
}

export function usageResetToneSession(sessionKey?: string): void {
  if (!sessionKey) toneMarked.clear()
  else toneMarked.delete(sessionKey)
}

export function usageFlush(): void {
  controller.wake()
}
