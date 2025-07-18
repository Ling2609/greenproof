// server/upload.ts
import dotenv from 'dotenv';
dotenv.config();
console.log('LIGHTHOUSE_API_KEY:', process.env.LIGHTHOUSE_API_KEY);

import express from 'express';
import multer from 'multer';
import fs from 'fs';
import path from 'path';
import lighthouse from '@lighthouse-web3/sdk';

const app = express();
const upload = multer({ dest: 'uploads/' });

// Note: Ensure you have your LIGHTHOUSE_API_KEY in your .env file
const lighthouseApiKey = process.env.LIGHTHOUSE_API_KEY!; 

app.post('/upload', upload.single('file'), async (req, res) => {
  if (!req.file) {
    return res.status(400).json({ error: 'No file uploaded' });
  }

  const filePath = path.resolve(req.file.path);

  try {
    // The lighthouse SDK upload function expects a file path or a Blob
    // We'll use the file path since it's a server-side upload
    const uploadResponse = await lighthouse.upload(filePath, lighthouseApiKey);

    // The response contains the CID
    const cid = uploadResponse.data.Hash;

    // Clean up the temporary file
    fs.unlinkSync(filePath);

    // Lighthouse provides its own gateway for retrieval
    res.json({ url: `https://gateway.lighthouse.storage/ipfs/${cid}` });

  } catch (err: unknown) {
    console.error(err);
    // You'll need to parse the specific error from lighthouse if needed
    if (err instanceof Error) {
      res.status(500).json({ error: err.message });
    } else {
      res.status(500).json({ error: 'Unknown error' });
    }
  }
});

app.listen(3001, () => console.log('🚀 Backend running at http://localhost:3001'));