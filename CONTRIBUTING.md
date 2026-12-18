# Contributing to sonor

Thank you for your interest in contributing to sonor! This document provides guidelines and instructions for contributing.

## Code of Conduct

This project adheres to a Code of Conduct that all contributors are expected to follow. Please read [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) before contributing.

## Getting Started

### Prerequisites

- Rust 1.70 or later
- Python 3.10 or later
- Git

### Setting Up Development Environment

1. **Clone the repository:**
   ```bash
   git clone https://github.com/yourusername/sonor.git
   cd sonor
   ```

2. **Install Rust dependencies:**
   ```bash
   cargo build
   ```

3. **Install Python development tools:**
   ```bash
   pip install maturin pytest pytest-cov
   ```

4. **Build the Python extension:**
   ```bash
   maturin develop
   ```

## Development Workflow

### Running Tests

**Rust tests:**
```bash
# Run all tests
cargo test

# Run specific test
cargo test test_name

# Run with output
cargo test -- --nocapture
```

**Python tests:**
```bash
# Run all tests
pytest

# Run with coverage
pytest --cov=sonor --cov-report=html
```

### Code Style

**Rust:**
- Follow standard Rust formatting: `cargo fmt`
- Run clippy for linting: `cargo clippy -- -D warnings`
- Use meaningful variable names
- Add documentation comments for public APIs

**Python:**
- Follow PEP 8 style guide
- Use type hints where applicable
- Add docstrings for public functions

### Building Examples

```bash
# Build real-time audio examples
cargo build --example twinkle_star --features realtime-audio

# Run examples
cargo run --example twinkle_star --features realtime-audio
```

## Making Changes

### Branch Naming

- `feature/description` - New features
- `fix/description` - Bug fixes
- `docs/description` - Documentation updates
- `refactor/description` - Code refactoring
- `test/description` - Test additions/modifications

### Commit Messages

Follow the [Conventional Commits](https://www.conventionalcommits.org/) specification:

```
<type>(<scope>): <description>

[optional body]

[optional footer]
```

**Types:**
- `feat`: New feature
- `fix`: Bug fix
- `docs`: Documentation changes
- `style`: Code style changes (formatting, etc.)
- `refactor`: Code refactoring
- `test`: Test additions/modifications
- `chore`: Build process or auxiliary tool changes

**Examples:**
```
feat(oscillators): add triangle wave oscillator
fix(filters): correct biquad coefficient calculation
docs(readme): update installation instructions
```

### Pull Request Process

1. **Create a feature branch:**
   ```bash
   git checkout -b feature/your-feature-name
   ```

2. **Make your changes:**
   - Write clear, concise code
   - Add tests for new functionality
   - Update documentation as needed
   - Ensure all tests pass

3. **Commit your changes:**
   ```bash
   git add .
   git commit -m "feat: add new feature"
   ```

4. **Push to your fork:**
   ```bash
   git push origin feature/your-feature-name
   ```

5. **Create a Pull Request:**
   - Provide a clear description of the changes
   - Reference any related issues
   - Ensure CI checks pass
   - Request review from maintainers

### Pull Request Checklist

- [ ] Code follows project style guidelines
- [ ] Tests added/updated for changes
- [ ] Documentation updated (if applicable)
- [ ] All tests pass locally
- [ ] Commit messages follow conventional commits
- [ ] No merge conflicts with main branch
- [ ] PR description clearly explains the changes

## Architecture Guidelines

### Adding New Audio Elements

When adding new audio element types:

1. **Implement the complete protocol:**
   - `sample()` - Generate next sample
   - `sample_pluck()` - Trigger pluck envelopes
   - `set_on()` / `set_off()` - Activation control
   - `set_scale()` / `get_scale()` - Amplitude control
   - `get_type()` / `get_name()` - Type identification
   - `msg()` - Message bus interface
   - `dump()` - Serialization

2. **Add Python bindings:**
   - Use `#[pyclass]` and `#[pymethods]` attributes
   - Provide `*_rust()` methods for direct Rust API access

3. **Write tests:**
   - Unit tests in `tests/test_*.rs`
   - Integration tests with other elements
   - Serialization round-trip tests

4. **Update documentation:**
   - Add docstrings to Python methods
   - Update README.md with examples
   - Add to CHANGELOG.md

### Performance Considerations

- Avoid allocations in `sample()` methods
- Pre-calculate constants in constructors
- Use epsilon comparisons for float operations
- Profile hot paths before optimizing
- Consider SIMD opportunities for batch processing

## Documentation

### Code Documentation

**Rust:**
```rust
/// Brief description of the function
///
/// # Arguments
///
/// * `param1` - Description of param1
/// * `param2` - Description of param2
///
/// # Returns
///
/// Description of return value
///
/// # Examples
///
/// ```
/// let result = function(arg1, arg2);
/// ```
pub fn function(param1: Type1, param2: Type2) -> ReturnType {
    // implementation
}
```

**Python:**
```python
def function(param1: Type1, param2: Type2) -> ReturnType:
    """Brief description of the function.
    
    Args:
        param1: Description of param1
        param2: Description of param2
        
    Returns:
        Description of return value
        
    Examples:
        >>> result = function(arg1, arg2)
    """
    pass
```

### README Updates

When adding significant features:
- Add to Features section
- Provide usage examples
- Update Quick Start if applicable

## Reporting Issues

### Bug Reports

Include:
- Clear description of the issue
- Steps to reproduce
- Expected vs actual behavior
- Environment details (OS, Rust version, Python version)
- Minimal code example demonstrating the issue

### Feature Requests

Include:
- Clear description of the feature
- Use cases and motivation
- Proposed API (if applicable)
- Willingness to implement

## Release Process

(For maintainers)

1. Update version in `Cargo.toml` and `pyproject.toml`
2. Update `CHANGELOG.md`
3. Create release commit: `chore: release v0.x.0`
4. Tag release: `git tag v0.x.0`
5. Push: `git push && git push --tags`
6. Build and publish to crates.io: `cargo publish`
7. Build and publish to PyPI: `maturin publish`

## Questions?

- Open an issue for questions
- Join discussions in GitHub Discussions
- Check existing issues and PRs

## License

By contributing to sonor, you agree that your contributions will be licensed under the BSD 3-Clause License.
