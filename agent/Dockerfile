FROM python:3.12-slim

RUN pip install --no-cache-dir uv

WORKDIR /app
COPY pyproject.toml ./
RUN uv pip install --system --no-cache "mistralai-agents>=1.1.2,<1.2" "httpx>=0.28"
COPY main.py ./
