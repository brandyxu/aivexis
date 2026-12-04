const TURN = Math.PI * 2
const MAX_PIXELS = 2_500_000

// 固定种子让粒子在重绘、调整窗口尺寸和静态模式下保持一致，不产生跳闪。
function seedRandom(seed: number) {
  return () => {
    seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0
    return seed / 4294967296
  }
}

export function createLoginOrbit(canvas: HTMLCanvasElement, { primary, secondary }: { primary: string; secondary: string }) {
  const context = canvas.getContext('2d')
  if (!context) return
  const ctx = context
  const random = seedRandom(417263)
  const dust = Array.from({ length: 166 }, () => ({ x: random(), y: random(), weight: random() }))
  // 只用主题的两种色相，以透明度和景深区分粒子层；几何分组保持不变。
  const palette = [primary, primary, secondary, secondary, primary] as const
  const particles = palette.map((_, band) => Array.from({ length: band === 4 ? 130 : 810 }, () => {
    const lane = Math.floor(random() * 7) - 3
    return { angle: random() * TURN, lane, jitter: (random() - .5) * .041, weight: random(), height: (random() - .5) * .10 }
  }))
  let width = 0, height = 0
  let centerX = 0, centerY = 0, radius = 0, sinRoll = 0, cosRoll = 1, sinTilt = 0, cosTilt = 1
  let portrait = false
  let screenX = 0, screenY = 0, depth = 0

  function resize(nextWidth: number, nextHeight: number) {
    if (!nextWidth || !nextHeight) return
    width = nextWidth
    height = nextHeight
    // 限制实际像素数；超高分屏和超宽屏不会按设备像素比无限增大画布。
    const scale = Math.min(window.devicePixelRatio || 1, 1.75, Math.sqrt(MAX_PIXELS / (width * height)))
    canvas.width = Math.max(1, Math.round(width * scale))
    canvas.height = Math.max(1, Math.round(height * scale))
    ctx.setTransform(canvas.width / width, 0, 0, canvas.height / height, 0, 0)
    portrait = width < 680
    centerX = width * (portrait ? .51 : .50)
    centerY = height * (portrait ? .51 : .50)
    radius = portrait ? Math.min(width * 1.02, height * .50) : Math.min(width * .535, height * .76)
    const roll = portrait ? -1.21 : -.51
    const tilt = portrait ? 1.14 : 1.05
    sinRoll = Math.sin(roll); cosRoll = Math.cos(roll)
    sinTilt = Math.sin(tilt); cosTilt = Math.cos(tilt)
  }

  // 先倾斜环面，再透视投影并旋转到对角线方向；复用计算结果以免每粒每帧分配对象。
  function project(angle: number, lane: number, jitter: number, altitude: number, time: number) {
    const warp = Math.sin(3 * angle + lane * .48 + time * .22)
    const orbit = .99 + lane * .027 + warp * .046 + jitter
    const x = orbit * Math.cos(angle)
    const y = orbit * Math.sin(angle)
    const z = altitude + warp * .072 + lane * .011
    depth = y * sinTilt + z * cosTilt
    const planeY = y * cosTilt - z * sinTilt
    const perspective = radius * (2.95 / (2.95 - depth))
    screenX = centerX + (x * cosRoll - planeY * sinRoll) * perspective
    screenY = centerY + (x * sinRoll + planeY * cosRoll) * perspective
  }

  function draw(time: number) {
    if (!width || !height) return
    ctx.clearRect(0, 0, width, height)
    ctx.fillStyle = primary
    for (const point of dust) {
      ctx.globalAlpha = .05 + point.weight * .20
      const size = .45 + point.weight * .8
      ctx.fillRect(point.x * width, point.y * height, size, size)
    }

    // 纤维只取稀疏采样作为轮廓；主要亮度和动势由沿同一环面运动的粒子构成。
    for (let lane = -3; lane <= 3; lane++) {
      ctx.strokeStyle = lane > 0 ? secondary : primary
      ctx.beginPath()
      for (let i = 0; i <= 128; i++) {
        project(i / 128 * TURN, lane, 0, 0, time)
        if (i === 0) ctx.moveTo(screenX, screenY)
        else ctx.lineTo(screenX, screenY)
      }
      // 宽淡描边提供一层雾化色带，细描边给流动粒子留出清晰的轨道。
      ctx.lineWidth = lane % 3 === 0 ? 8 : 4
      ctx.globalAlpha = lane % 3 === 0 ? .025 : .017
      ctx.stroke()
      ctx.lineWidth = .8
      ctx.globalAlpha = lane % 3 === 0 ? .27 : .15
      ctx.stroke()
    }

    for (let band = 0; band < particles.length; band++) {
      ctx.fillStyle = palette[band]!
      const group = particles[band]!
      // 手机减少粒子数而保留高亮点；粒子沿时间轴运动，不直接按帧累加位置。
      const step = portrait && band !== 4 ? 2 : 1
      for (let i = 0; i < group.length; i += step) {
        const p = group[i]!
        const angle = p.angle + time * (.069 + p.lane * .0035)
        project(angle, p.lane, p.jitter, p.height, time)
        if (screenX < -8 || screenX > width + 8 || screenY < -8 || screenY > height + 8) continue
        const front = (depth + 1.15) / 2.3
        const crest = .54 + .46 * (.5 + .5 * Math.sin(angle * 2 - time * .27 + band * .8))
        const size = (.48 + p.weight * (band === 4 ? 1.65 : 1.12)) * (.82 + front * .40)
        if (band === 4 && p.weight > .7) {
          ctx.globalAlpha = .075 * crest
          ctx.fillRect(screenX - size, screenY - size, size * 3, size * 3)
        }
        ctx.globalAlpha = (.15 + p.weight * .49 + front * .22) * crest
        ctx.fillRect(screenX, screenY, size, size)
      }
    }
    ctx.globalAlpha = 1
  }

  return { resize, draw }
}
