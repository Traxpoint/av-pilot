const B = 'http://localhost:8080';
async function api(tok, path, method = 'GET', body) {
  const r = await fetch(B + path, { method, headers: { 'content-type': 'application/json', ...(tok ? { authorization: 'Bearer ' + tok } : {}) }, body: body ? JSON.stringify(body) : undefined });
  const t = await r.text(); if (!r.ok) console.log('ERR', method, path, r.status, t);
  try { return JSON.parse(t); } catch { return t; }
}
(async () => {
  const { token } = await api(null, '/api/auth/login', 'POST', { username: 'admin', password: 'AvPilot-Demo-2026' });
  const A = (p, m, b) => api(token, p, m, b);
  // Einrichtungsassistent nicht über die übrigen Bilder legen (eigene Bilder: t_setup.js)
  await A('/api/setup', 'PUT', { dismissed: true });
  // Benutzergruppen + Benutzer
  const ug = await A('/api/user-groups', 'POST', { name: 'Technik', admin: false });
  const ug2 = await A('/api/user-groups', 'POST', { name: 'Haustechnik-Admins', admin: true });
  await A('/api/users', 'POST', { username: 'techniker', password: 'Techniker-2026', groups: [ug.id] });
  await A('/api/users', 'POST', { username: 'mueller', password: 'Mueller-2026!', groups: [ug2.id] });
  // Verbindungsgruppen + Verbindungen
  const g1 = await A('/api/groups', 'POST', { name: 'Halle 1', color: '#2563eb' });
  const g2 = await A('/api/groups', 'POST', { name: 'Netzwerk', color: '#16a34a' });
  const conns = [
    ['Stagebox FOH (SSH)', 'ssh', g1.id, '10.10.1.10', 22, 'admin'],
    ['Q-SYS Core (Telnet)', 'telnet', g1.id, '10.10.1.30', 23, 'admin'],
    ['Mediaserver (RDP)', 'rdp', g1.id, '10.10.1.50', 3389, 'technik'],
    ['Switch Etage 3', 'ssh', g2.id, '10.10.3.5', 22, 'netadmin'],
    ['Align Controller', 'ssh', g2.id, '10.10.0.2', 22, 'admin'],
  ];
  for (const [name, protocol, group_id, host, port, username] of conns)
    await A('/api/connections', 'POST', { id: '', name, protocol, group_id, host, port, username, auth_method: 'password', password: null, notes: '', post_login: [], forwards: [], allowed_groups: [] });
  // Geräte
  const ev = (s, src) => ({ standard: s, source: src });
  const devs = [
    { name: 'Stagebox Dante 32', host: '127.0.0.5', group: 'Halle 1/FOH', vendor: 'Beispiel Audio', model: 'SB-32', location: 'FOH-Rack', community: 'public', snmp: { enabled: true, version: 'v2c', port: 161, poll_interval: 60 }, monitor: { tcp_port: null, traps: true }, access: { username: 'admin', protocol: 'ssh', port: 22, web_url: 'http://127.0.0.5' }, evidence: [ev('dante', 'sysDescr: „dante“'), ev('aes67', 'sysDescr: „aes67“')] },
    { name: 'PTZ-Kamera Bühne', host: '10.10.1.21', group: 'Halle 1/Bühne', vendor: 'Beispiel Video', model: 'PTZ-20', evidence: [ev('ndi', 'mDNS _ndi._tcp')], monitor: { tcp_port: 80 } },
    { name: 'Q-SYS Core', host: '10.10.1.30', group: 'Halle 1/Technikraum', evidence: [ev('qsys', 'QDP-Ankündigung')], monitor: { tcp_port: 1710 } },
    { name: 'IPMX-Encoder Saal', host: '10.10.2.60', group: 'Halle 2', evidence: [ev('ipmx', 'NMOS IS-04: transport:hkep'), ev('nmos', 'mDNS _nmos-node._tcp')] },
    { name: 'SDVoE-Encoder 1', host: '10.10.2.70', group: 'Halle 2', evidence: [ev('sdvoe', 'TCP 6970')] },
    { name: 'Broadcast-Gateway', host: '10.10.2.40', group: 'Halle 2', evidence: [ev('st2110', 'SDP raw/90000'), ev('nmos', 'mDNS _nmos-node._tcp')] },
    { name: 'Switch Etage 3', host: '10.10.3.5', group: '', vendor: 'NETGEAR', model: 'M4250', monitor: { tcp_port: 22 } },
  ];
  const ids = {};
  for (const d of devs) { const r = await A('/api/devices', 'POST', d); ids[d.name] = r.id || (r.device && r.device.id); }
  console.log(JSON.stringify(ids));
  // Trap-Einstellungen + Mail
  await A('/api/mail/smtp', 'PUT', { host: 'smtp.example.org', port: 587, security: 'starttls', tls_insecure: false, from: 'av-pilot@example.org', username: 'av-pilot@example.org', password: 'geheim' });
  await A('/api/snmp/settings', 'PUT', { accept_unverified_traps: false, trap_community: 'avtraps', mail: { enabled: true, recipients: ['technik@example.org', 'leitstand@example.org'], only_verified: true, devices: [], match_traps: '', exclude_traps: '', throttle_minutes: 5, max_per_hour: 20 } });
  require('fs').writeFileSync(require('path').join(__dirname, 'ids.json'), JSON.stringify(ids));
})();
