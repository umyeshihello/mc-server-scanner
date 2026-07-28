import os
import re
import subprocess
from threading import Thread

import requests
from mcstatus import JavaServer

from mc_whitelist import check_whitelist

WEBHOOK = os.environ.get('WEBHOOK_URL') or 'https://canary.discord.com/api/webhooks/1387291621833445497/44nJ6UoSAZHhmbS9dmVUjO3a3BqD1OpJGlQlnTywQ5HPZLRxY72zrecpFpc9U-PVh9_W'
PORT = 25565
SCAN_RATE = int(os.environ.get('SCAN_RATE', '1000'))


def get_ips(command, shell=True):
    p = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, shell=shell)
    while True:
        retcode = p.poll()
        line = p.stdout.readline()
        match = re.search(r'\b(?:[0-9]{1,3}\.){3}[0-9]{1,3}\b', str(line))
        if match is not None:
            yield match.group()
        if retcode is not None:
            break


def check_server(ip_address, port):
    try:
        server = JavaServer(ip_address, port, timeout=10)
        status = server.status()
        whitelisted = check_whitelist(ip_address, port, version_name=status.version.name)

        return {
            'ip': ip_address,
            'version_name': status.version.name,
            'players_online': status.players.online,
            'players_max': status.players.max,
            'latency': f'{status.latency:.2f} ms',
            'whitelisted': whitelisted,
            'status': 'success',
        }
    except Exception as e:
        return {'ip': ip_address, 'error': str(e), 'status': 'error'}


def check_and_post(ip_address, port):
    result = check_server(ip_address, port)
    print(result)
    if result['status'] != 'success':
        return

    wl = result.get('whitelisted')
    if wl is True:
        wl_str = '⚠️ WHITELISTED'
        color = 0xE74C3C  # red
    elif wl is False:
        wl_str = 'open'
        color = 0x2ECC71  # green
    else:
        wl_str = 'unknown'
        color = 0x95A5A6  # grey

    ip = result['ip']
    embed = {
        'title': f'🌍 {ip}',
        'url': f'https://ipinfo.io/{ip}',
        'color': color,
        'fields': [
            {'name': 'Version', 'value': result['version_name'], 'inline': True},
            {'name': 'Players', 'value': f"{result['players_online']}/{result['players_max']}", 'inline': True},
            {'name': 'Latency', 'value': result['latency'], 'inline': True},
            {'name': 'Status', 'value': wl_str, 'inline': False},
            {'name': '🔗 Links',
             'value': f'[ipinfo.io](https://ipinfo.io/{ip})  •  [Shodan](https://www.shodan.io/host/{ip})',
             'inline': False},
        ],
        'footer': {'text': 'mc-server-scanner'},
    }

    requests.post(WEBHOOK, json={'embeds': [embed]})


if __name__ == '__main__':
    for ip in get_ips(
        f'masscan 0.0.0.0/0 -p{PORT} --exclude 255.255.255.255 --max-rate {SCAN_RATE}'
    ):
        print(ip)
        t = Thread(
            target=check_and_post,
            args=(ip, PORT),
        )
        t.start()
