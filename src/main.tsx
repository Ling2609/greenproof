import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { BrowserRouter } from 'react-router-dom'
import App from './App'
import { Safety } from './Safety'
import './index.css'

if (import.meta.env.PROD && 'serviceWorker' in navigator) navigator.serviceWorker.register('/sw.js')

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <BrowserRouter>
      <Safety>
        <App />
      </Safety>
    </BrowserRouter>
  </StrictMode>,
)
