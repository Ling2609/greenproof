import { Link } from 'react-router-dom';
import Button from './Button';

const Navbar = () => {

  return (
    <nav className="flex justify-between items-center h-20 bg-green-800 text-white">
      <div className="flex-1">{/* left spacer */}</div>
      <ul className="list-none flex gap-x-12 cursor-pointer m-4">
        <li><Link to="/feature1">Feature 1</Link></li>
        <li><Link to="/feature2">Feature 2</Link></li>
        <li><Link to="/feature3">Feature 3</Link></li>
        <li><Link to="/feature4">Feature 4</Link></li>
        <li><Link to="/feature5">Feature 5</Link></li>
      </ul>

      <div className="flex-1 flex justify-end">
        {/* change the button title if needed. change the "/feature3" to the log in file name */}
        <Button title="Log In" link="/feature3" />
      </div>

      <div className="flex-1 flex justify-end">{/* right spacer */}</div>
    </nav>
  );
};

export default Navbar