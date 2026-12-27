// SVG 来自 assets/logos，Canvas 使用同源透明位图，避免依赖端上 SVG 解码。
export const brands = ['Leica', 'Sony', 'Fujifilm', 'Canon', 'Nikon', 'Hasselblad', 'Apple']
export function brandData(make: string) {
  const name = brands.find((b) => make.toLowerCase().includes(b.toLowerCase()))
  if (!name) return
  const path = '/logos/' + name.toLowerCase()
  return { name, vector: path + '.svg', image: path + '.png' }
}
