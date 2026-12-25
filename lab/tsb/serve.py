"""python serve.py [port]: the page on http://127.0.0.1:8017 for the PC, and for a phone after
`adb reverse tcp:8017 tcp:8017`. Results of the trial are saved in results/."""
import http.server, os, sys, time
here = os.path.dirname(os.path.abspath(__file__))
class H(http.server.SimpleHTTPRequestHandler):
    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map, '.js': 'text/javascript', '.mjs': 'text/javascript'}
    def __init__(self, *a): super().__init__(*a, directory=here)
    def end_headers(self): self.send_header('Cache-Control', 'no-store'); super().end_headers()
    def log_message(self, *a): pass
    def do_POST(self):
        d = self.rfile.read(int(self.headers['Content-Length'])); os.makedirs(os.path.join(here, 'results'), exist_ok=True)
        open(os.path.join(here, 'results', time.strftime('trial %Y-%m-%d %H-%M-%S.json')), 'wb').write(d); self.send_response(204); self.end_headers()
http.server.ThreadingHTTPServer(('127.0.0.1', int(sys.argv[1]) if len(sys.argv) > 1 else 8017), H).serve_forever()
