import React, { useState, useRef } from 'react';

const Feature1 = () => {
  // State for file management and form inputs
  const [file, setFile] = useState<File | null>(null);
  const [caption, setCaption] = useState('');
  
  // State for UI feedback
  const [uploading, setUploading] = useState(false);
  const [error, setError] = useState('');
  const [uploadSuccess, setUploadSuccess] = useState(false); // New state for success message
  
  // State for uploaded URLs
  const [imageUrl, setImageUrl] = useState('');
  const [metadataUrl, setMetadataUrl] = useState('');

  // Ref for the hidden file input to trigger it programmatically
  const fileInputRef = useRef<HTMLInputElement>(null);

  // Handles file selection from the input
  const handleFileChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const selectedFile = e.target.files?.[0] || null;
    setFile(selectedFile);
    // Clear any previous errors or success messages when a new file is selected
    setError('');
    setUploadSuccess(false);
    setImageUrl('');
    setMetadataUrl('');
  };

  // Triggers the hidden file input click
  const handleFileSelectClick = () => {
    fileInputRef.current?.click();
  };

  // Handles the upload process to IPFS via the backend
  const handleUpload = async () => {
    // Basic validation: ensure a file is selected
    if (!file) {
      setError('Please select an image file to upload.');
      return;
    }

    // Reset UI states before starting upload
    setUploading(true);
    setError('');
    setUploadSuccess(false);
    setImageUrl('');
    setMetadataUrl('');

    try {
      // 1. Upload the image file to the backend (which then uploads to IPFS)
      const formData = new FormData();
      formData.append('file', file);

      const imageRes = await fetch('/upload', {
        method: 'POST',
        body: formData,
      });

      // Check if the image upload was successful
      if (!imageRes.ok) {
        const errorData = await imageRes.json();
        throw new Error(errorData.error || 'Image upload failed');
      }

      const imageData = await imageRes.json();
      const ipfsImageUrl = imageData.url;
      setImageUrl(ipfsImageUrl); // Store the IPFS URL for the image

      // 2. Prepare and upload metadata (caption, image URL) to the backend (IPFS)
      const metadata = {
        name: file.name,
        caption,
        image: ipfsImageUrl,
        timestamp: new Date().toISOString(),
        // Add more metadata fields as needed for your Sui NFT
        description: caption, // Common NFT metadata field
        properties: {
          fileType: file.type,
          fileSize: file.size,
        },
      };

      // Create a Blob from the JSON metadata and then a File object
      const metadataBlob = new Blob([JSON.stringify(metadata, null, 2)], { // Added null, 2 for pretty printing JSON
        type: 'application/json',
      });

      const metadataFile = new File([metadataBlob], 'metadata.json', {
        type: 'application/json',
      });

      const metadataForm = new FormData();
      metadataForm.append('file', metadataFile);

      const metadataRes = await fetch('/upload', {
        method: 'POST',
        body: metadataForm,
      });

      // Check if the metadata upload was successful
      if (!metadataRes.ok) {
        const errorData = await metadataRes.json();
        throw new Error(errorData.error || 'Metadata upload failed');
      }

      const metadataData = await metadataRes.json();
      setMetadataUrl(metadataData.url); // Store the IPFS URL for the metadata
      setUploadSuccess(true); // Indicate successful upload

    } catch (err: unknown) {
      // Catch and display any errors during the upload process
      if (err instanceof Error) {
        console.error('Upload error:', err);
        setError(`Upload failed: ${err.message}`);
      } else {
        console.error('An unexpected error occurred:', err);
        setError('An unexpected error occurred during upload. Please try again.');
      }
    } finally {
      setUploading(false); // Always set uploading to false when done
    }
  };

  // Resets all states to allow for a new submission
  const handleReset = () => {
    setFile(null);
    setCaption('');
    setUploading(false);
    setError('');
    setUploadSuccess(false);
    setImageUrl('');
    setMetadataUrl('');
    if (fileInputRef.current) {
      fileInputRef.current.value = ''; // Clear the file input visually
    }
  };

  return (
    // Link to load Inter font from Google Fonts
    // In a real app, this would typically be in public/index.html or App.tsx
    <>
      <link href="https://fonts.googleapis.com/css2?family=Inter:wght@300;400;500;600;700&display=swap" rel="stylesheet" />

      <div className="min-h-screen flex items-center justify-center bg-gradient-to-br from-green-50 to-blue-50 p-4 font-inter">
        <div className="w-full max-w-xl bg-white p-8 rounded-2xl shadow-2xl space-y-7 border border-gray-200">
          <h1 className="text-4xl font-extrabold text-center text-green-700 mb-6 drop-shadow-sm">
            Submit Your Proof
          </h1>

          {/* Input Section */}
          {!uploadSuccess && (
            <div className="space-y-6">
              {/* File Input Area */}
              <div>
                <label className="block text-lg font-semibold text-gray-700 mb-2">Select Image</label>
                <div
                  className="w-full p-6 border-2 border-dashed border-green-300 rounded-xl text-center cursor-pointer hover:border-green-500 transition-all duration-300 bg-green-50"
                  onClick={handleFileSelectClick}
                >
                  <input
                    type="file"
                    accept="image/*"
                    onChange={handleFileChange}
                    ref={fileInputRef}
                    className="hidden" // Hide the default file input
                  />
                  {file ? (
                    <p className="text-green-800 font-medium text-base">File selected: <span className="font-semibold">{file.name}</span></p>
                  ) : (
                    <p className="text-gray-600 text-base">Click or drag an image here</p>
                  )}
                  <p className="text-gray-500 text-sm mt-1">(Max 24GB)</p>
                </div>
              </div>

              {/* Caption Input */}
              <div>
                <label htmlFor="caption" className="block text-lg font-semibold text-gray-700 mb-2">Caption</label>
                <input
                  id="caption"
                  type="text"
                  value={caption}
                  onChange={(e) => setCaption(e.target.value)}
                  className="w-full px-4 py-3 border border-gray-300 rounded-lg focus:ring-2 focus:ring-green-400 focus:border-transparent outline-none transition-all duration-200 text-gray-800"
                  placeholder="e.g., 'Planted 5 trees in the community garden!'"
                />
              </div>

              {/* Error Message */}
              {error && (
                <p className="text-red-600 font-medium text-base bg-red-50 p-3 rounded-lg border border-red-200">
                  {error}
                </p>
              )}

              {/* Submit Button */}
              <button
                onClick={handleUpload}
                disabled={uploading || !file} // Disable if no file or uploading
                className={`w-full py-3 rounded-lg font-bold text-lg transition-all duration-300
                  ${uploading
                    ? 'bg-green-400 cursor-not-allowed flex items-center justify-center'
                    : 'bg-green-600 text-white hover:bg-green-700 shadow-md hover:shadow-lg'
                  } disabled:opacity-60 disabled:cursor-not-allowed`}
              >
                {uploading ? (
                  <>
                    <svg className="animate-spin -ml-1 mr-3 h-5 w-5 text-white" xmlns="http://www.w3.org/2000/svg" fill="none" viewBox="0 0 24 24">
                      <circle className="opacity-25" cx="12" cy="12" r="10" stroke="currentColor" strokeWidth="4"></circle>
                      <path className="opacity-75" fill="currentColor" d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4zm2 5.291A7.962 7.962 0 014 12H0c0 3.042 1.135 5.824 3 7.938l3-2.647z"></path>
                    </svg>
                    Uploading...
                  </>
                ) : (
                  'Submit Proof'
                )}
              </button>
            </div>
          )}

          {/* Success Display Section */}
          {uploadSuccess && (
            <div className="pt-8 border-t border-gray-200 space-y-6 text-center">
              <h2 className="text-3xl font-bold text-green-600">Proof Submitted Successfully!</h2>
              <p className="text-gray-700 text-lg">Your proof has been uploaded to IPFS.</p>

              {imageUrl && (
                <div className="bg-green-50 p-4 rounded-lg border border-green-200 shadow-sm">
                  <p className="font-semibold text-green-800 mb-2">Image Preview:</p>
                  <img
                    src={imageUrl}
                    alt="Uploaded Proof"
                    className="w-full max-h-72 object-contain rounded-lg shadow-md border border-gray-100 mx-auto"
                  />
                  <p className="text-gray-600 text-sm mt-3 break-all">
                    <span className="font-semibold">Image URL:</span>{' '}
                    <a
                      href={imageUrl}
                      target="_blank"
                      rel="noopener noreferrer"
                      className="text-blue-600 hover:underline"
                    >
                      {imageUrl}
                    </a>
                  </p>
                </div>
              )}

              {metadataUrl && (
                <div className="bg-blue-50 p-4 rounded-lg border border-blue-200 shadow-sm">
                  <p className="font-semibold text-blue-800 mb-2">Metadata URL:</p>
                  <a
                    href={metadataUrl}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="text-blue-600 hover:underline break-all text-base"
                  >
                    {metadataUrl}
                  </a>
                  <p className="text-gray-600 text-sm mt-2">
                    This URL contains the link to your image and caption.
                    You will submit this to your Sui smart contract.
                  </p>
                </div>
              )}

              {/* Submit New Proof Button */}
              <button
                onClick={handleReset}
                className="w-full py-3 rounded-lg font-bold text-lg bg-gray-200 text-gray-800 hover:bg-gray-300 transition-all duration-300 shadow-md hover:shadow-lg mt-6"
              >
                Submit New Proof
              </button>
            </div>
          )}
        </div>
      </div>
    </>
  );
};

export default Feature1;
