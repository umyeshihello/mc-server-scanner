FROM python:3.12-slim

RUN apt-get update && apt-get install -y --no-install-recommends \
    git build-essential libpcap-dev \
    && rm -rf /var/lib/apt/lists/*

RUN git clone --depth=1 https://github.com/robertdavidgraham/masscan /tmp/masscan \
    && cd /tmp/masscan && make -j$(nproc) && make install \
    && rm -rf /tmp/masscan

WORKDIR /app
COPY requirements.txt .
RUN pip install --no-cache-dir -r requirements.txt
COPY scan.py mc_whitelist.py ./

ENTRYPOINT ["python3", "-u", "scan.py"]
