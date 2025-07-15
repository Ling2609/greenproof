import React, { useState } from 'react';
import { uploadToIPFS } from '../utils/uploadToIPFS';

const SubmitProofForm = () => {
  const [file, setFile] = useState<File | null>(null);
  const [caption, setCaption] = useState('');
  const [uploading, setUploading] = useState(false);
  const [url, setUrl] = useState('');

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!file) return;

    setUploading(true);
    const ipfsUrl = await uploadToIPFS(file);
    setUploading(false);

    if (ipfsUrl) {
      setUrl(ipfsUrl);
      console.log('Image uploaded to:', ipfsUrl);
      // You can now call the smart contract function here
    }
  };

  return (
    <form onSubmit={handleSubmit} className="space-y-4 p-4 max-w-md mx-auto">
      <input
        type="file"
        accept="image/*"
        onChange={(e) => setFile(e.target.files?.[0] || null)}
        required
      />
      <input
        type="text"
        placeholder="Caption"
        value={caption}
        onChange={(e) => setCaption(e.target.value)}
        required
        className="border p-2 w-full"
      />
      <button type="submit" disabled={uploading} className="bg-green-600 text-white px-4 py-2 rounded">
        {uploading ? 'Uploading...' : 'Submit Proof'}
      </button>

      {url && (
        <div className="mt-4">
          <p>Uploaded Image:</p>
          <img src={url} alt="Uploaded" className="w-full max-h-64 object-contain mt-2" />
        </div>
      )}
    </form>
  );
};

export default SubmitProofForm;
