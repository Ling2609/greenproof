import { Link } from 'react-router-dom';
type ButtonProps = {
  title: string;
  link: string;
  onClick?: () => void;
};

const Button = ({ title, link , onClick }: ButtonProps) => {
  return (
    <Link
      to={link}
      onClick={onClick}
      className="w-25 h-10 flex items-center justify-center font-semibold bg-green-500 text-white rounded-lg hover:bg-green-600 transition cursor-pointer"
    >
      {title}
    </Link>
  );
};


export default Button