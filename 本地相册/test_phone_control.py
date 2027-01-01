"""Synthetic adapter, routing and pinned HTTPS tests. No user photos or devices."""
import http.client
import json
import os
from pathlib import Path
import socket
import ssl
import tempfile
import threading
from types import SimpleNamespace
import unittest
from unittest.mock import patch

import test_support


class PhoneRoutes(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        folder = self.folder = Path(temp.name)
        env = patch.dict(os.environ, LOCALAPPDATA=str(folder),
                         ALBUM_ROOT=str(folder), ALBUM_DATA=str(folder / "data"))
        env.start()
        self.addCleanup(env.stop)
        import phone_control as control
        self.control = control
        self.bridge = control.b
        state = patch.multiple(self.bridge, STATE=folder, AUTH=folder / "devices.json",
                               CERT=folder / "test.pem", KEY=folder / "test.key")
        state.start()
        self.addCleanup(state.stop)

    def test_sync_receipt_counts(self):
        valid = self.bridge.valid_sync_receipt
        self.assertTrue(valid("done/0/0", 0))
        self.assertTrue(valid("done/2/2", 2))
        self.assertTrue(valid("done/14/7", 14))
        for result in ("done/1/1", "done/2/3", "done/2/-1", "done/2/01", "done/2/" + "9" * 5000):
            self.assertFalse(valid(result, 2))

    def test_stop_closes_idle_reverse_channels_before_restart(self):
        b=self.bridge
        b.identity()
        with socket.socket() as phone:
            phone.bind(("127.0.0.1",0))
            phone.listen(2)
            phone.settimeout(3)
            with patch.object(b,"PORT",phone.getsockname()[1]):
                server=b._reverse_channels(b.State(),"127.0.0.1","127.0.0.1")
                try:
                    with phone.accept()[0] as first, phone.accept()[0] as second:
                        server.shutdown()
                        for conn in (first,second):
                            conn.settimeout(.4)
                            self.assertEqual(conn.recv(1),b"")
                finally:server.shutdown()

    def test_reverse_channels_replenish_after_same_address_disconnect(self):
        b = self.bridge
        b.identity()
        with socket.socket() as phone:
            phone.bind(("127.0.0.1", 0))
            phone.listen(2)
            phone.settimeout(4)
            with patch.object(b, "PORT", phone.getsockname()[1]):
                server = b._reverse_channels(b.State(), "127.0.0.1", "127.0.0.1")
                try:
                    with phone.accept()[0] as a, phone.accept()[0] as c:
                        old = {s.getpeername() for s in (a, c)}
                    with phone.accept()[0] as a, phone.accept()[0] as c:
                        self.assertFalse(old.intersection(s.getpeername() for s in (a, c)))
                        context = ssl.create_default_context(cafile=str(b.CERT))
                        with context.wrap_socket(a, server_hostname="Shiguang Local Album") as client:
                            client.settimeout(4)
                            client.sendall(b"GET /upload-status HTTP/1.0\r\n\r\n")
                            self.assertIn(b" 401 ", client.recv(1024).splitlines()[0])
                finally:
                    server.shutdown()

    def test_live_interfaces_only_and_lan_preference(self):
        b = self.bridge
        entries = {"Tailscale": "100.77.0.2", "ISP": "100.77.0.3", "Offline": "192.168.1.6",
                   "Wi-Fi": "192.168.1.5", "Gone": "192.168.1.7", "WAN": "8.8.8.8",
                   "Wildcard": "0.0.0.0", "Ethernet": "10.2.3.4"}
        stats = {k: SimpleNamespace(isup=k != "Offline") for k in entries if k != "Gone"}
        addrs = {k: [SimpleNamespace(family=socket.AF_INET, address=v)] for k, v in entries.items()}
        (self.folder / "last-local.txt").write_text(entries["Ethernet"])
        with patch.object(b.psutil, "net_if_stats", return_value=stats) as query, \
                patch.object(b.psutil, "net_if_addrs", return_value=addrs):
            self.assertEqual([a for a, _ in self.control.options()], ["10.2.3.4", "192.168.1.5", "100.77.0.2"])
            query.assert_called_once()
            stats["Tailscale"].isup = False
            with self.assertRaises(ValueError):
                self.control.Hub().start("100.77.0.2")

    def test_address_and_peer_boundaries(self):
        b = self.bridge
        for addr in ["100.64.0.0", "100.127.255.255"]:
            self.assertTrue(b.tailscale_adapter(addr, "Tailscale"))
            self.assertFalse(b.tailscale_adapter(addr, "Wi-Fi"))
        for addr in ["100.63.255.255", "100.128.0.0", "127.0.0.1", "", "192.168.0.1", "::1"]:
            self.assertFalse(b.tailscale_adapter(addr, "Tailscale"))
        server = SimpleNamespace(server_address=("100.77.0.2", b.PORT))
        for peer in ["127.0.0.1", "192.168.0.5", "8.8.8.8"]:
            self.assertFalse(b.Server.verify_request(server, None, (peer, 1)))
        self.assertTrue(b.Server.verify_request(server, None, ("100.87.3.2", 1)))

    def test_overlay_has_no_lan_discovery_and_requires_explicit_address(self):
        hub, b = self.control.Hub(), self.bridge
        last = self.folder / "last-local.txt"
        last.write_text("192.168.1.2")
        with patch.object(b, "addresses", return_value=["100.77.0.2  Tailscale"]), \
                patch.object(b, "identity"), patch.object(b.State, "refresh"), \
                patch.object(b, "Server") as tcp, patch.object(b, "Roaming") as roam:
            with self.assertRaises(ValueError):
                hub.start("")
            hub.start("100.77.0.2")
            self.assertEqual(tcp.call_args[0][0], ("100.77.0.2", b.PORT))
            roam.assert_not_called()
            self.assertEqual(len(hub.servers), 1)
            self.assertEqual(last.read_text(), "192.168.1.2")
            hub.stop()
            tcp.return_value.server_close.assert_called_once()
            self.assertFalse(hub.state)

    def test_wireless_controls_are_independent_and_scoped(self):
        import wireless
        hub,b=self.control.Hub(),self.bridge
        local,peer="192.168.1.11","192.168.1.22"
        with patch.object(b,"addresses",return_value=[local+"  Wi-Fi"]), patch.object(b,"identity"), \
                patch.object(b.State,"refresh"),patch.object(b,"Server"),patch.object(b,"Roaming"), \
                patch("catalog.pending_count",return_value=0):
            def click(action):
                return hub.handle(dict(action=action,host=local),1)
            with self.assertRaises(ValueError):click("receive")
            self.assertFalse(hub.state)
            b.AUTH.write_text('["paired"]')
            result=click("receive")
            self.assertGreater(result["receive"],1790)
            self.assertFalse(result["albumSync"])
            st=hub.state
            self.assertTrue(wireless.permitted(st,local,peer))
            self.assertFalse(wireless.book_access(st,local,peer))
            self.assertTrue(click("albums")["albumSync"])
            self.assertTrue(wireless.book_access(st,local,peer))
            self.assertFalse(wireless.book_access(st,local,"100.80.1.2"))
            self.assertEqual(click("pause")["receive"],0)
            self.assertFalse(wireless.permitted(st,local,peer))
            self.assertTrue(wireless.book_access(st,local,peer))
            self.assertFalse(click("noalbums")["albumSync"])
            click("stop")
            self.assertFalse(wireless.book_access(st,local,peer))

    def test_dual_shares_auth_and_closes_both_addresses(self):
        hub, b = self.control.Hub(), self.bridge
        local, remote = "192.168.1.2", "100.77.0.2"
        with patch.object(b, "addresses", return_value=[local+"  Wi-Fi", remote+"  Tailscale"]), \
                patch.object(b, "identity"), patch.object(b.State, "refresh"), \
                patch.object(b, "Server") as tcp, patch.object(b, "Roaming") as roam:
            hub.start(local, True)
            self.assertEqual([call.args for call in tcp.call_args_list],
                             [((ip, b.PORT), hub.state) for ip in (local, remote)])
            self.assertEqual(hub.state.routes, {"local": local, "tailscale": remote})
            roam.assert_called_once_with(hub.state, local, "")
            hub.stop()
            self.assertEqual(tcp.return_value.server_close.call_count, 2)
            roam.return_value.server_close.assert_called_once()

    def test_dual_rolls_back_when_second_bind_fails(self):
        hub, b = self.control.Hub(), self.bridge
        with patch.object(b, "addresses", return_value=["192.168.1.2  Wi-Fi", "100.77.0.2  Tailscale"]), \
                patch.object(b, "identity"), patch.object(b.State, "refresh"), \
                patch.object(b, "Server") as tcp, patch.object(b, "Roaming") as roam:
            first = tcp.return_value
            tcp.side_effect = [first, OSError()]
            with self.assertRaises(ValueError):
                hub.start("192.168.1.2", True)
            first.server_close.assert_called_once()
            self.assertEqual(hub.servers, [])
            self.assertIsNone(hub.state)
            roam.assert_not_called()

    def test_lan_keeps_discovery(self):
        hub, b = self.control.Hub(), self.bridge
        with patch.object(b, "addresses", return_value=["192.168.1.2  Wi-Fi"]), \
                patch.object(b, "identity"), patch.object(b.State, "refresh"), \
                patch.object(b, "Server"), patch.object(b, "Roaming") as roam:
            hub.start("")
            roam.assert_called_once_with(hub.state, "192.168.1.2", "")
            self.assertEqual((self.folder / "last-local.txt").read_text(), "192.168.1.2")
            hub.stop()

    def test_update_requires_paired_device_and_verified_release(self):
        import app_release
        b=self.bridge
        state=b.State()
        folder=self.folder/'release'
        pin=b.identity()
        manifest=self.folder/'AndroidManifest.xml'
        manifest.write_text('<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="org.shiguang.album" android:versionCode="71" android:versionName="1.24.0"/>')
        package=self.folder/'demo.apk'
        package.write_bytes(b'fixture for transport')
        info=app_release.publish(folder,manifest,package,pin)
        hub=self.control.Hub()
        state.last_seen=0
        hub.state=state
        hub.host='192.168.1.1'
        hub.revision=1
        with patch.object(b,'RELEASE',folder),patch.object(self.control,'options',return_value=[]),patch('catalog.pending_count',return_value=0):
            with self.assertRaises(ValueError):hub.handle({'action':'offer-update'},1)
            state.tokens=[b.digest('unit-key')]
            ctx=ssl.create_default_context(cafile=str(b.CERT))
            ctx.check_hostname=False
            with b.Server(('127.0.0.1',0),state) as server:
                thread=threading.Thread(target=server.serve_forever,args=(.03,),daemon=True)
                thread.start()
                def get(path,auth='unit-key'):
                    conn=http.client.HTTPSConnection(*server.server_address,context=ctx,timeout=3)
                    try:
                        conn.request('GET','/app-update/'+path,headers={'Authorization':'Bearer '+auth})
                        reply=conn.getresponse()
                        return reply.status,reply.read()
                    finally:conn.close()
                try:
                    self.assertEqual(get('check','wrong')[0],401)
                    self.assertFalse(json.loads(get('notice')[1])['available'])
                    self.assertEqual(json.loads(get('check')[1])['code'],71)
                    status=hub.handle({'action':'offer-update'},1)
                    self.assertIn('1.24.0',status['appUpdate'])
                    self.assertEqual(len(json.loads(get('notice')[1])['offer']),24)
                    self.assertEqual(get(info['sha256']),(200,package.read_bytes()))
                    self.assertIn('电脑已发出',app_release.display(state)[0])
                    cancelled=hub.handle({'action':'cancel-update'},1)
                    self.assertFalse(cancelled['updateOffered'])
                    self.assertFalse(json.loads(get('notice')[1])['available'])
                    self.assertTrue(json.loads(get('check')[1])['available'])
                    self.assertEqual(get('0'*64)[0],409)
                    self.assertEqual(get('other.apk')[0],404)
                    state.update_offer=(0,'','','')
                    self.assertFalse(json.loads(get('notice')[1])['available'])
                    (folder/app_release.APK).write_bytes(b'x'*info['size'])
                    self.assertEqual(get(info['sha256'])[0],503)
                    with self.assertRaises(ValueError):hub.handle({'action':'offer-update'},1)
                    state.tokens=[]
                    self.assertEqual(get(info['sha256'])[0],401)
                finally:
                    server.shutdown()
                    thread.join(2)

    def test_https_pair_once_and_read_only(self):
        b = self.bridge
        b.identity()
        state = b.State()
        state.catalog = ([{"tag": "example"}], {})
        ctx = ssl.create_default_context(cafile=str(b.CERT))
        ctx.check_hostname = False  # Trust only the freshly generated test certificate.
        with b.Server(("127.0.0.1", 0), state) as server:
            thread = threading.Thread(target=server.serve_forever, args=(0.03,), daemon=True)
            thread.start()

            def request(path, body=None, token=""):
                con = http.client.HTTPSConnection(*server.server_address, context=ctx, timeout=3)
                try:
                    headers = {"Authorization": "Bearer " + token} if token else {}
                    con.request("GET" if body is None else "POST", path, body, headers)
                    response = con.getresponse()
                    return response.status, response.read()
                finally:
                    con.close()
            try:
                code = state.code
                self.assertEqual(request("/catalog")[0], 401)
                self.assertEqual(request("/pair", str((int(code)+1)%100000000).zfill(8))[0], 403)
                status, data = request("/pair", code)
                self.assertEqual(status, 200)
                token = json.loads(data)["token"]
                self.assertEqual(request("/pair", code)[0], 403)
                self.assertEqual(request("/ping", token=token), (200, b'{"count":1}'))
                self.assertEqual(request("/catalog", token=token)[0], 200)
                self.assertEqual(request("/delete", "12345678", token)[0], 403)
                self.assertEqual(request("/upload/plan","[]")[0],401)
                self.assertEqual(request("/upload/plan","[]",token)[0],403)
                self.assertEqual(request("/upload-status",token=token)[0],200)
                self.assertEqual(request("/share/absent")[0],404)
                import time,file_versions
                archive=self.folder/'test.zip'
                archive.write_bytes(b'synthetic ZIP')
                state.shared=('unit',time.monotonic()+30,archive,file_versions.version('unit',archive.stat()))
                self.assertEqual(request("/share/unit"),(200,b'synthetic ZIP'))
                state.shared=('unit',time.monotonic()-1,archive,state.shared[-1])
                self.assertEqual(request("/share/unit")[0],404)
                state.forget()
                self.assertEqual(request("/catalog", token=token)[0], 401)
            finally:
                server.shutdown()
                thread.join(2)


if __name__ == "__main__":
    unittest.main()
