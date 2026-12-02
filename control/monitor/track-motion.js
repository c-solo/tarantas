'use strict';

(() => {
  const svg = document.getElementById('robot');
  const status = document.getElementById('track-status');
  if (!svg || !status) return;

  const keys = {
    near: [[404,61,470,85],[395,69,457,99],[366,89,433,115],[344,107,410,136],
           [320,126,389,154],[296,146,369,173],[277,162,355,188],[258,180,331,206],
           [242,199,325,227],[233,221,326,254],[241,239,329,269],[250,254,336,286],
           [263,271,347,300],[281,286,355,318],[308,305,375,330]],
    far: [[175,62,196,73],[155,64,176,75],[136,69,154,79],[116,81,135,92],
          [96,93,117,104],[76,105,99,116],[56,116,78,127],[38,128,63,140],
          [24,140,47,155],[17,156,43,169]],
  };
  const arrows = {near: [[383,131],[309,186]], far: [[119,89],[59,123]]};
  const sides = [
    {side:'near', joint:'left_drive_joint', label:'левая'},
    {side:'far', joint:'right_drive_joint', label:'правая'},
  ];
  const tracks = sides.map(({side,joint,label}) => {
    const plain = svg.querySelector(`[data-belt="${side}"]`);
    const links = svg.querySelector(`[data-links="${side}"]`);
    const rollers = [...svg.querySelectorAll(`[data-wheel="${side}"]`)];
    const arrow = svg.querySelector(`[data-arrow="${side}"]`);
    const marks = keys[side];
    const lines = marks.slice(1).map(() => {
      const line = document.createElementNS('http://www.w3.org/2000/svg', 'line');
      links.append(line);
      return line;
    });
    return {side,joint,label,plain,links,rollers,arrow,marks,lines,angle:0,speed:null,direction:null};
  });

  const STALE_MS = 2000;
  const NOISE_RAD_S = 0.03;
  const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');
  const format = new Intl.NumberFormat('ru', {maximumFractionDigits:1});
  let last = performance.now();
  let expires = 0;

  function draw(track) {
    // Preserve the phase on pause; reverse using the same phase for links and rollers.
    const treadCycles = track.angle / 0.45;
    const offset = (treadCycles % 1 + 1) % 1;
    for (const wheel of track.rollers) {
      wheel.setAttribute('transform', `rotate(${(-track.angle * 180 / Math.PI) % 360})`);
    }
    track.lines.forEach((line, i) => {
      const a = track.marks[i], b = track.marks[i+1];
      ['x1','y1','x2','y2'].forEach((name, idx) => {
        line.setAttribute(name, (a[idx]+(b[idx]-a[idx])*offset).toFixed(1));
      });
      line.setAttribute('opacity', (i===0 ? offset : i===track.marks.length-2 ? 1-offset : 1).toFixed(2));
    });
  }

  function markDirection(track, direction) {
    if (track.direction === direction) return;
    track.direction = direction;
    track.plain.classList.toggle('running', direction !== 0);
    track.links.classList.toggle('running', direction !== 0);
    track.arrow.classList.toggle('running', direction !== 0);
    if (direction) {
      const [a,b] = direction > 0 ? arrows[track.side] : [...arrows[track.side]].reverse();
      track.arrow.setAttribute('d', `M${a.join(' ')} L${b.join(' ')}`);
    }
  }

  window.setTrackTelemetry = sample => {
    const data = sample?.status === 'received' ? sample.value : null;
    const valid = Array.isArray(data?.name) && Array.isArray(data?.velocity)
      && Number.isFinite(sample?.age_s) && sample.age_s >= 0;
    expires = valid ? performance.now()+Math.max(0,STALE_MS-sample.age_s*1000) : 0;
    for (const track of tracks) {
      const speed = valid ? data.velocity[data.name.indexOf(track.joint)] : null;
      track.speed = Number.isFinite(speed) ? speed : null;
    }
  };

  for (const track of tracks) draw(track);
  function animate(now) {
    const dt = Math.max(0, Math.min(0.05, (now-last)/1000));
    last = now;
    const fresh = now < expires;
    const descriptions = [];
    for (const track of tracks) {
      const speed = fresh ? track.speed : null;
      const direction = speed === null || Math.abs(speed)<NOISE_RAD_S ? 0 : Math.sign(speed);
      markDirection(track,direction);
      descriptions.push(`${track.label}: ${speed === null ? 'нет данных' : direction === 0 ? 'стоит' : `${format.format(speed)} рад/с`}`);
      if (direction && !reducedMotion.matches) {
        track.angle += dt * Math.max(-20,Math.min(20,speed));
        draw(track);
      }
    }
    const text = `Нос слева · Энкодеры: ${descriptions.join(' · ')}`;
    if (status.textContent !== text) status.textContent=text;
    requestAnimationFrame(animate);
  }
  requestAnimationFrame(animate);
})();
