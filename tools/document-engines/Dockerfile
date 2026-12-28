FROM debian:trixie-slim
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get dist-upgrade -y --no-install-recommends && \
    DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    bubblewrap poppler-utils libreoffice-writer calibre util-linux fonts-dejavu-core && \
    rm -rf /var/lib/apt/lists/* && mkdir -p /work && \
    dpkg-query -W > /usr/share/rustv-engine-packages.tsv
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    git git-lfs && rm -rf /var/lib/apt/lists/* && \
    dpkg-query -W > /usr/share/rustv-runtime-packages.tsv
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    tigervnc-standalone-server && rm -rf /var/lib/apt/lists/* && \
    dpkg-query -W > /usr/share/rustv-runtime-packages.tsv
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    openssh-client dbus-daemon libglib2.0-0t64 libcairo2 libpangocairo-1.0-0 \
    libx11-6 libxkbcommon0 xkb-data && rm -rf /var/lib/apt/lists/* && \
    dpkg-query -W > /usr/share/rustv-runtime-packages.tsv
