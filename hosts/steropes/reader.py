"""Opens a web page and gives back its main text, without menus and adverts.

LibreChat expects a service called Firecrawl for this. This answers the one request it
makes: POST /v2/scrape with a link.
"""

import json
import os
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import trafilatura
from trafilatura.settings import use_config

SETTINGS = use_config()
SETTINGS.set("DEFAULT", "DOWNLOAD_TIMEOUT", "10")
SETTINGS.set("DEFAULT", "MAX_FILE_SIZE", "10000000")


def read(url):
    if not url.startswith(("http://", "https://")):
        return {"success": False, "error": "That isn't a web link."}
    page = trafilatura.fetch_url(url, config=SETTINGS)
    text = page and trafilatura.extract(
        page, url=url, output_format="markdown", include_links=True, config=SETTINGS
    )
    if not text:
        return {"success": False, "error": "Couldn't read that page."}
    about = trafilatura.extract_metadata(page, default_url=url)
    metadata = {"sourceURL": url, "title": (about and about.title) or ""}
    return {"success": True, "data": {"markdown": text, "metadata": metadata}}


class Handler(BaseHTTPRequestHandler):
    timeout = 30

    def do_POST(self):
        if self.path != "/v2/scrape":
            return self.send_error(404)
        try:
            size = min(int(self.headers.get("Content-Length", 0)), 100_000)
            url = json.loads(self.rfile.read(size))["url"].strip()
        except (ValueError, KeyError, TypeError, AttributeError):
            return self.send_error(400)
        try:
            result = read(url)
        except Exception as error:  # a strange page shouldn't get in the way of the others
            result = {"success": False, "error": str(error)}
        print("read" if result["success"] else "FAILED", url, flush=True)

        reply = json.dumps(result).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(reply)))
        self.end_headers()
        self.wfile.write(reply)

    def log_message(self, *_):
        pass


if __name__ == "__main__":
    ThreadingHTTPServer(("0.0.0.0", int(os.environ["PORT"])), Handler).serve_forever()
