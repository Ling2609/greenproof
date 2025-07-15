export async function uploadToIPFS(file: File): Promise<string | null> {
  const formData = new FormData();
  formData.append('file', file);

  try {
    const res = await fetch('https://api.4everland.org/ipfs/upload', {
      method: 'POST',
      headers: {
        Authorization: `Bearer ${import.meta.env.VITE_4EVERLAND_TOKEN}`,
      },
      body: formData,
    });

    const data = await res.json();
    return `https://${data.cid}.ipfs.dweb.link/${file.name}`;
  } catch (err) {
    console.error('Upload failed:', err);
    return null;
  }
}
