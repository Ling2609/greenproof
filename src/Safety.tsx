import { Component, type ReactNode } from 'react'

/** If a page crashes, says so and offers a way out instead of going blank. */
export class Safety extends Component<{ children: ReactNode }, { broke: boolean }> {
  state = { broke: false }
  static getDerivedStateFromError() {
    return { broke: true }
  }
  render() {
    if (!this.state.broke) return this.props.children
    return (
      <main className="page-narrow space-y-4">
        <h1>This page stopped working</h1>
        <p>Nothing you saved is lost. Reload to carry on.</p>
        <button className="btn" onClick={() => location.reload()}>Reload</button>
      </main>
    )
  }
}
